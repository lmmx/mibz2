#![forbid(unsafe_code)]

use crate::{bytes_to_runs, Book, CoreVertex, RefinedColumn};

/// Dense BWT oracle on small inputs: computes F, LF, P = LF^{-1}, cycle period, and decoded bytes.
pub struct DenseBwt {
    pub n: usize,
    pub p: usize,
    pub l: Vec<u8>,
    pub f: Vec<u8>,
    pub lf: Vec<usize>,
    pub psi: Vec<usize>,
    pub period: usize,
}

impl DenseBwt {
    pub fn new(l: &[u8], p: usize) -> Self {
        let n = l.len();
        assert!(n > 0 && p < n);
        let mut counts = [0usize; 256];
        for &c in l {
            counts[c as usize] += 1;
        }
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            starts[c] = acc;
            acc += counts[c];
        }
        let mut f = vec![0u8; n];
        let mut pos = 0;
        for (c, &cnt) in counts.iter().enumerate() {
            for _ in 0..cnt {
                f[pos] = c as u8;
                pos += 1;
            }
        }
        let mut cur = starts;
        let mut lf = vec![0usize; n];
        let mut psi = vec![0usize; n];
        for (i, &c) in l.iter().enumerate() {
            let j = cur[c as usize];
            cur[c as usize] += 1;
            lf[i] = j;
            psi[j] = i;
        }
        // Compute period of orbit containing p under psi.
        let mut x = p;
        let mut period = 0usize;
        loop {
            x = psi[x];
            period += 1;
            if x == p || period > n {
                break;
            }
        }
        Self {
            n,
            p,
            l: l.to_vec(),
            f,
            lf,
            psi,
            period,
        }
    }

    pub fn is_primitive(&self) -> bool {
        self.period == self.n
    }

    /// Decode the forward BWT output starting at `p`: `F[p], F[psi[p]], ...`.
    pub fn decode_forward(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.n);
        let mut x = self.p;
        for _ in 0..self.n {
            out.push(self.f[x]);
            x = self.psi[x];
        }
        out
    }

    /// Verify every single vertex and slot of a 1-core (or partial 1-core) against dense `F` and `psi`:
    /// - Every live L-rank in `0..n` belongs to some vertex with total slot spelling equal to `F[x], F[psi[x]], ...`
    /// - Exiting slot `i` at `f_start + i` lands via `psi` on the exact next vertex's L-slot.
    /// - Walking from `p` through the 1-core reproduces `decode_forward()` byte-for-byte.
    pub fn verify_core(&self, core: &[CoreVertex], book: &Book, require_full_1core: bool) {
        let col = RefinedColumn::from_runs(&bytes_to_runs(&self.l), self.n as u32, self.p as u32);
        let mut l_cut = vec![false; self.n + 1];
        let mut f_cut = vec![false; self.n + 1];
        for &x in &col.l_pos {
            l_cut[x as usize] = true;
        }
        for &x in &col.f_pos {
            f_cut[x as usize] = true;
        }

        let mut total_bytes = 0usize;
        let mut l_owner = vec![usize::MAX; self.n];
        let mut f_owner = vec![usize::MAX; self.n];
        let mut word_bytes: Vec<Vec<u8>> = Vec::with_capacity(core.len());

        for (vi, v) in core.iter().enumerate() {
            assert!(v.w > 0);
            assert_eq!(col.l_pos[v.l_lo as usize], v.l_start);
            assert_eq!(col.l_pos[v.l_hi as usize], v.l_start + v.w);
            assert_eq!(col.f_pos[v.f_lo as usize], v.f_start);
            assert_eq!(col.f_pos[v.f_hi as usize], v.f_start + v.w);

            let mut wb = Vec::new();
            book.spell(v.word, &mut wb);
            assert_eq!(wb.len(), book.word_len(v.word) as usize);
            total_bytes += (v.w as usize) * wb.len();

            // Check no internal budget-1 coincidence (always true for both full and truncated WOC-1!).
            for t in 1..(v.w as usize) {
                assert!(
                    !(l_cut[v.l_start as usize + t] && f_cut[v.f_start as usize + t]),
                    "surviving coincidence at offset {t} in vertex {v:?}"
                );
            }

            // Check slot-by-slot spelling and transition against dense orbit!
            for off in 0..(v.w as usize) {
                let lr = v.l_start as usize + off;
                let fr = v.f_start as usize + off;
                assert_eq!(l_owner[lr], usize::MAX, "duplicate L ownership at {lr}");
                assert_eq!(f_owner[fr], usize::MAX, "duplicate F ownership at {fr}");
                l_owner[lr] = vi;
                f_owner[fr] = vi;

                let mut x = lr;
                for (step, &want) in wb.iter().enumerate() {
                    assert_eq!(self.f[x], want, "spelling mismatch at L={lr} step={step}");
                    if step + 1 < wb.len() {
                        x = self.psi[x];
                    }
                }
                assert_eq!(x, fr, "vertex exit F-rank mismatch at L={lr}");
            }
            word_bytes.push(wb);
        }
        assert_eq!(total_bytes, self.n, "conservation sum(w * |W|) == n failed");

        if require_full_1core {
            // Check NO remaining non-protected full match exists!
            for (vi, v) in core.iter().enumerate() {
                if v.f_hi - v.f_lo == 1 {
                    let s = col.f_to_l[v.f_lo as usize];
                    if s != col.p_strip {
                        let target_l = col.l_pos[s as usize] as usize;
                        let target_vi = l_owner[target_l];
                        if target_vi != usize::MAX {
                            let tv = core[target_vi];
                            assert!(
                                !(tv.l_start as usize == target_l && tv.w == v.w),
                                "unsmoothed full match {vi} -> {target_vi} across strip {s}"
                            );
                        }
                    }
                }
            }
        }

        // Direct walk on the 1-core from p must match decode_forward() byte-for-byte!
        let mut walked = Vec::with_capacity(self.n);
        let mut x = self.p;
        while walked.len() < self.n {
            let vi = l_owner[x];
            assert_ne!(vi, usize::MAX, "unmapped live L-rank {x}");
            let v = core[vi];
            let off = x - v.l_start as usize;
            walked.extend_from_slice(&word_bytes[vi]);
            x = self.psi[v.f_start as usize + off];
        }
        assert_eq!(x, self.p, "1-core walk did not close on primary mark p");
        assert_eq!(walked, self.decode_forward(), "1-core walk bytes mismatch");
    }
}

/// Witness demonstrating that width-ordered monotonicity FAILS at budget K = 2:
/// cutting a q=2 path splits an edge (q-1 = 1) and creates a new cut inside a strictly wider vertex.
#[derive(Clone, Debug)]
pub struct K2Counterexample {
    pub l: Vec<u8>,
    pub p: usize,
    pub narrow_vertex: (u32, u32, u32),
    pub wider_vertex: (u32, u32, u32),
    pub cut_offsets: Vec<((u32, u32, u32), u32)>,
    pub new_width_after_split: Vec<u32>,
    pub wider_gains_new_match_or_cut: String,
}

/// Find the smallest primitive binary BWT where the 1-core has a budget-2 path that passes through
/// a narrower vertex (width w1) and a strictly wider vertex (width w2 > w1), so cutting that q=2
/// path splits an edge and cuts the strictly wider vertex (and can even expose a budget-1 match on
/// a piece of width >= w1!).
pub fn find_minimal_k2_counterexample() -> Option<K2Counterexample> {
    for n in 3usize..=11 {
        for mask in 1usize..((1usize << n) - 1) {
            let mut l = vec![0u8; n];
            for (i, slot) in l.iter_mut().enumerate() {
                *slot = ((mask >> i) & 1) as u8;
            }
            let d = DenseBwt::new(&l, 0);
            if !d.is_primitive() {
                continue;
            }
            for p in 0..n {
                let runs = bytes_to_runs(&l);
                let col = RefinedColumn::from_runs(&runs, n as u32, p as u32);
                let woc = crate::run_woc1(&col, 1);
                if woc.closed_cycle || woc.core.len() <= 1 {
                    continue;
                }
                // Build L-cut and F-cut maps and owner arrays for the 1-core.
                let mut l_owner = vec![usize::MAX; n];
                for (vi, v) in woc.core.iter().enumerate() {
                    for off in 0..(v.w as usize) {
                        l_owner[v.l_start as usize + off] = vi;
                    }
                }
                let mut f_cut = vec![false; n + 1];
                for &x in &col.f_pos {
                    f_cut[x as usize] = true;
                }
                let mut l_cut = vec![false; n + 1];
                for &x in &col.l_pos {
                    l_cut[x as usize] = true;
                }

                // Look for an uncut L-head in a vertex v1 of width w1 whose q=2 path steps into
                // a strictly wider vertex v2 of width w2 > w1 and finishes on an F-cut of v2!
                let d_p = DenseBwt::new(&l, p);
                for v1 in &woc.core {
                    if v1.w < 2 {
                        continue;
                    }
                    for s in (v1.l_lo + 1)..v1.l_hi {
                        let hx = col.l_pos[s as usize] as usize;
                        let t1 = hx - v1.l_start as usize;
                        let fx1 = v1.f_start as usize + t1;
                        if f_cut[fx1] {
                            continue; // would be q=1 (impossible in 1-core)
                        }
                        // Project gap fx1 under P (same offset inside strip containing fx1).
                        // Since fx1 is not an F-cut, the strip containing fx1-1 and fx1 maps gap fx1 to psi[fx1].
                        let x2 = d_p.psi[fx1];
                        let vi2 = l_owner[x2];
                        let v2 = woc.core[vi2];
                        let t2 = x2 - v2.l_start as usize;
                        if t2 == 0 || t2 >= v2.w as usize {
                            continue;
                        }
                        let fx2 = v2.f_start as usize + t2;
                        if f_cut[fx2] && v2.w > v1.w {
                            // Found! A budget-2 cut initiated at a gap of narrow vertex v1 (width v1.w)
                            // splits the edge from v1 to v2 and cuts strictly wider vertex v2 (width v2.w > v1.w)!
                            // Check if splitting v2 creates a piece of width >= v1.w or a new full match.
                            let p2_left = t2 as u32;
                            let p2_right = v2.w - p2_left;
                            let desc = format!(
                                "q=2 path starts at internal L-cut of narrow vertex ({},{},w={}) at t={}, crosses into strictly wider vertex ({},{},w={}) at t={} (which is an F-cut), splitting 1 edge and cutting the w={} vertex into widths ({}, {})",
                                v1.l_start, v1.f_start, v1.w, t1,
                                v2.l_start, v2.f_start, v2.w, t2,
                                v2.w, p2_left, p2_right
                            );
                            return Some(K2Counterexample {
                                l,
                                p,
                                narrow_vertex: (v1.l_start, v1.f_start, v1.w),
                                wider_vertex: (v2.l_start, v2.f_start, v2.w),
                                cut_offsets: vec![
                                    ((v1.l_start, v1.f_start, v1.w), t1 as u32),
                                    ((v2.l_start, v2.f_start, v2.w), t2 as u32),
                                ],
                                new_width_after_split: vec![
                                    t1 as u32,
                                    v1.w - t1 as u32,
                                    p2_left,
                                    p2_right,
                                ],
                                wider_gains_new_match_or_cut: desc,
                            });
                        }
                    }
                }
            }
        }
    }
    None
}

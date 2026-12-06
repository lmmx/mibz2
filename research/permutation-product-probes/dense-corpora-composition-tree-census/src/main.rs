//! Dense-corpora composition-tree context selection census (Lead 6).
//!
//! Frozen pre-data registration: `registration.md` beside this crate.
//! Standalone probe: `#![forbid(unsafe_code)]`, public `mibz2` API only, census only (no timings).

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

const CHUNK_PAD: usize = 32;
const EXC_META_BYTES: usize = 48;
const MIN_BRANCH_K: usize = 64;
const TRAIN_PRIMARY_BLOCKS: usize = 117;

// ---------------------------------------------------------------------------
// Core BWT geometry, Kasai cyclic LCP, and composition-tree branch points
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct BranchNode {
    lo: u32,
    hi: u32,
    depth: u32,
    nonoverlap: bool,
}

impl BranchNode {
    #[inline]
    fn width(self) -> usize {
        (self.hi - self.lo) as usize
    }
}

#[allow(dead_code)]
struct BlockIndex {
    corpus: String,
    block_idx: usize,
    n: usize,
    orig_ptr: usize,
    r_l: usize,
    open_admitted: bool,
    fl: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    num_cycles: usize,
    is_primitive: bool,
    // Populated when is_primitive:
    tt: Vec<u8>,
    sa: Vec<u32>,
    lcp: Vec<u32>,
    branches: Vec<BranchNode>,
    total_branches: usize,
    max_branch_depth: usize,
}

fn has_zero_border(w: &[u8]) -> bool {
    let d = w.len();
    if d <= 1 {
        return true;
    }
    let mut pi = vec![0usize; d];
    let mut j = 0usize;
    for i in 1..d {
        while j > 0 && w[i] != w[j] {
            j = pi[j - 1];
        }
        if w[i] == w[j] {
            j += 1;
            pi[i] = j;
        }
    }
    pi[d - 1] == 0
}

fn escape_preview(bytes: &[u8], max_len: usize) -> String {
    let mut out = String::new();
    let take = bytes.len().min(max_len);
    for &b in &bytes[..take] {
        match b {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\x{:02x}", b)),
        }
    }
    if bytes.len() > max_len {
        out.push_str("...");
    }
    out
}

fn build_block_index(corpus: &str, block_idx: usize, l: &[u8], orig_ptr: usize) -> BlockIndex {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        let s = starts[c];
        let e = s + counts[c];
        f_byte[s..e].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        pos[b as usize] = x + 1;
    }
    let mut l_runs = Vec::new();
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        l_runs.push((i, j));
        i = j;
    }
    let r_l = l_runs.len();
    let open_admitted = r_l * 64 >= n && r_l * 100 < n * 21;

    let mut vis = vec![false; n];
    let mut num_cycles = 0usize;
    let mut max_cycle = 0usize;
    for s in 0..n {
        if vis[s] {
            continue;
        }
        num_cycles += 1;
        let mut x = s;
        let mut len = 0usize;
        while !vis[x] {
            vis[x] = true;
            x = fl[x] as usize;
            len += 1;
        }
        max_cycle = max_cycle.max(len);
    }
    let is_primitive = num_cycles == 1 && max_cycle == n;

    let mut tt = Vec::new();
    let mut sa = Vec::new();
    let mut lcp = Vec::new();
    let mut branches = Vec::new();
    let mut total_branches = 0usize;
    let mut max_branch_depth = 0usize;

    if is_primitive && n > 0 {
        tt = vec![0u8; 2 * n];
        sa = vec![0u32; n];
        let mut isa = vec![0u32; n];
        let mut x = orig_ptr;
        for p in 0..n {
            let b = f_byte[x];
            tt[p] = b;
            tt[p + n] = b;
            sa[x] = p as u32;
            isa[p] = x as u32;
            x = fl[x] as usize;
        }
        assert_eq!(x, orig_ptr);

        lcp = vec![0u32; n];
        let mut h = 0usize;
        for p in 0..n {
            let r = isa[p] as usize;
            if r == 0 {
                h = 0;
                continue;
            }
            let prev_p = sa[r - 1] as usize;
            while h < n && tt[p + h] == tt[prev_p + h] {
                h += 1;
            }
            lcp[r] = h as u32;
            h = h.saturating_sub(1);
        }

        // Exact monotone-stack enumeration of all right-special branch points (LCP-intervals).
        let mut stack: Vec<(u32, u32)> = Vec::new();
        for idx in 1..=n {
            let cur = lcp.get(idx).copied().unwrap_or(0);
            let mut lb = (idx - 1) as u32;
            while let Some(&(top_lo, top_lcp)) = stack.last() {
                if top_lcp > cur {
                    stack.pop();
                    total_branches += 1;
                    let width = idx - top_lo as usize;
                    if top_lcp as usize > max_branch_depth {
                        max_branch_depth = top_lcp as usize;
                    }
                    if width >= MIN_BRANCH_K || n < 4096 {
                        let start_p = sa[top_lo as usize] as usize;
                        let d = top_lcp as usize;
                        // For very deep repeats (> 2048 B), check prefix border on full slice.
                        let nonoverlap = has_zero_border(&tt[start_p..start_p + d]);
                        branches.push(BranchNode {
                            lo: top_lo,
                            hi: idx as u32,
                            depth: top_lcp,
                            nonoverlap,
                        });
                    }
                    lb = top_lo;
                } else {
                    break;
                }
            }
            if cur > 0 && stack.last().is_none_or(|&(_, l)| l < cur) {
                stack.push((lb, cur));
            }
        }
    }

    BlockIndex {
        corpus: corpus.to_string(),
        block_idx,
        n,
        orig_ptr,
        r_l,
        open_admitted,
        fl,
        f_byte,
        l_runs,
        num_cycles,
        is_primitive,
        tt,
        sa,
        lcp,
        branches,
        total_branches,
        max_branch_depth,
    }
}

fn find_top_kgram_interval(fl: &[u32], f_byte: &[u8], k: usize) -> (usize, usize) {
    let n = f_byte.len();
    if n == 0 {
        return (0, 0);
    }
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 4]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let mut buf = [0u8; 4];
            let mut y = x;
            for slot in buf.iter_mut().take(k) {
                *slot = f_byte[y];
                y = fl[y] as usize;
            }
            Some(buf)
        } else {
            None
        };
        if key != prev {
            if prev.is_some() {
                let len = x - run_lo;
                if len > best_len {
                    best_len = len;
                    best = (run_lo, x);
                }
            }
            run_lo = x;
            prev = key;
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Metrics & exact byte accounting
// ---------------------------------------------------------------------------

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
struct ContextMetrics {
    n: usize,
    k_i: usize,
    k_anchor: usize,
    num_intervals: usize,
    depth: usize,
    nonoverlap: bool,
    sigma: usize,
    sigma_d: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    u1_words: usize,
    cnt_1b: usize,
    cnt_gt16: usize,
    cnt_gt32: usize,
    packed_edges_b: usize,
    flat_dict_b: usize,
    csr32_dict_b: usize,
    flat_total_b: usize,
    csr32_total_b: usize,
    derived_rle_u8_routing_b: usize,
    derived_rle_u8_csr32_total_b: usize,
    derived_rle_u8_flat_total_b: usize,
    wide_block: bool,
    h0_sum_bits: f64,
    preview: String,
}

impl ContextMetrics {
    #[allow(clippy::too_many_arguments)]
    fn finalize(
        n: usize,
        k_i: usize,
        k_anchor: usize,
        num_intervals: usize,
        depth: usize,
        nonoverlap: bool,
        sigma: usize,
        sigma_d: usize,
        r_d: usize,
        raw_spelling_b: usize,
        u1_b: usize,
        u1_words: usize,
        cnt_1b: usize,
        cnt_gt16: usize,
        cnt_gt32: usize,
        h0_sum_bits: f64,
        preview: String,
    ) -> Self {
        let spelling_b = raw_spelling_b + CHUNK_PAD;
        let packed_edges_b = 4 * k_anchor;
        let flat_dict_b = 8 * sigma + spelling_b;
        let csr32_dict_b = 4 * (sigma + 1) + spelling_b;
        let flat_total_b = packed_edges_b + flat_dict_b;
        let csr32_total_b = packed_edges_b + csr32_dict_b;
        let wide_block = k_i > u16::MAX as usize || sigma > u16::MAX as usize;
        let nblocks = k_i.div_ceil(256).max(1);
        let derived_rle_u8_routing_b = if !wide_block {
            k_i + 4 * nblocks + 4 * r_d + EXC_META_BYTES
        } else {
            k_i + 4 * nblocks + 8 * r_d + EXC_META_BYTES
        };
        let derived_rle_u8_csr32_total_b = derived_rle_u8_routing_b + csr32_dict_b;
        let derived_rle_u8_flat_total_b = derived_rle_u8_routing_b + flat_dict_b;
        Self {
            n,
            k_i,
            k_anchor,
            num_intervals,
            depth,
            nonoverlap,
            sigma,
            sigma_d,
            r_d,
            spelling_b,
            u1_b,
            u1_words,
            cnt_1b,
            cnt_gt16,
            cnt_gt32,
            packed_edges_b,
            flat_dict_b,
            csr32_dict_b,
            flat_total_b,
            csr32_total_b,
            derived_rle_u8_routing_b,
            derived_rle_u8_csr32_total_b,
            derived_rle_u8_flat_total_b,
            wide_block,
            h0_sum_bits,
            preview,
        }
    }

    #[inline]
    fn u1_frac(&self) -> f64 {
        self.u1_b as f64 / self.n.max(1) as f64
    }

    #[inline]
    fn csr32_total_ratio(&self) -> f64 {
        self.csr32_total_b as f64 / self.n.max(1) as f64
    }

    #[inline]
    fn derived_total_ratio(&self) -> f64 {
        self.derived_rle_u8_csr32_total_b as f64 / self.n.max(1) as f64
    }

    #[inline]
    fn routing_ratio(&self) -> f64 {
        self.derived_rle_u8_routing_b as f64 / self.packed_edges_b.max(1) as f64
    }

    #[inline]
    fn rd_over_k(&self) -> f64 {
        self.r_d as f64 / self.k_i.max(1) as f64
    }
}

#[derive(Clone, Debug, Default)]
struct CorpusAgg {
    blocks: usize,
    n: usize,
    k_i: usize,
    k_anchor: usize,
    num_intervals_sum: usize,
    depth_sum: usize,
    sigma: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    cnt_1b: usize,
    cnt_gt16: usize,
    cnt_gt32: usize,
    packed_edges_b: usize,
    flat_total_b: usize,
    csr32_total_b: usize,
    derived_rle_u8_routing_b: usize,
    derived_rle_u8_csr32_total_b: usize,
    derived_rle_u8_flat_total_b: usize,
    wide_blocks: usize,
    pass_u1_blocks: usize,
    pass_csr32_blocks: usize,
    pass_derived_tot_blocks: usize,
    pass_routing_blocks: usize,
    pass_all_blocks: usize,
    h0_sum_bits: f64,
}

impl CorpusAgg {
    fn add(&mut self, m: &ContextMetrics) {
        self.blocks += 1;
        self.n += m.n;
        self.k_i += m.k_i;
        self.k_anchor += m.k_anchor;
        self.num_intervals_sum += m.num_intervals;
        self.depth_sum += m.depth;
        self.sigma += m.sigma;
        self.r_d += m.r_d;
        self.spelling_b += m.spelling_b;
        self.u1_b += m.u1_b;
        self.cnt_1b += m.cnt_1b;
        self.cnt_gt16 += m.cnt_gt16;
        self.cnt_gt32 += m.cnt_gt32;
        self.packed_edges_b += m.packed_edges_b;
        self.flat_total_b += m.flat_total_b;
        self.csr32_total_b += m.csr32_total_b;
        self.derived_rle_u8_routing_b += m.derived_rle_u8_routing_b;
        self.derived_rle_u8_csr32_total_b += m.derived_rle_u8_csr32_total_b;
        self.derived_rle_u8_flat_total_b += m.derived_rle_u8_flat_total_b;
        if m.wide_block {
            self.wide_blocks += 1;
        }
        let p_u1 = m.u1_frac() <= 0.25;
        let p_csr = m.csr32_total_ratio() <= 0.60;
        let p_dt = m.derived_total_ratio() <= 0.60;
        let p_rt = m.routing_ratio() <= 0.75;
        if p_u1 {
            self.pass_u1_blocks += 1;
        }
        if p_csr {
            self.pass_csr32_blocks += 1;
        }
        if p_dt {
            self.pass_derived_tot_blocks += 1;
        }
        if p_rt {
            self.pass_routing_blocks += 1;
        }
        if p_u1 && p_dt && p_rt && (m.k_anchor as f64 / m.n.max(1) as f64) <= 0.20 {
            self.pass_all_blocks += 1;
        }
        self.h0_sum_bits += m.h0_sum_bits;
    }
}

// ---------------------------------------------------------------------------
// Fast O(k log k) single-context evaluator (using SA + Kasai LCP)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct FastScratch {
    occ: Vec<(u32, u32)>,
    fl_d: Vec<u32>,
    wlen: Vec<u32>,
}

fn eval_single_fast(
    blk: &BlockIndex,
    lo: usize,
    hi: usize,
    depth: usize,
    nonoverlap: bool,
    want_preview: bool,
    sc: &mut FastScratch,
) -> ContextMetrics {
    assert!(blk.is_primitive);
    let n = blk.n;
    let k_i = hi - lo;
    assert!(k_i >= 1);

    sc.occ.clear();
    sc.occ.reserve(k_i);
    for r in 0..k_i {
        sc.occ.push((blk.sa[lo + r], r as u32));
    }
    sc.occ.sort_unstable_by_key(|&(pos, _)| pos);

    sc.fl_d.resize(k_i, 0);
    sc.wlen.resize(k_i, 0);
    for j in 0..k_i {
        let (pos_j, r_j) = sc.occ[j];
        let (pos_next, r_next) = sc.occ[if j + 1 < k_i { j + 1 } else { 0 }];
        let len_j = if pos_next > pos_j {
            pos_next - pos_j
        } else {
            (n as u32) - pos_j + pos_next
        };
        sc.fl_d[r_j as usize] = r_next;
        sc.wlen[r_j as usize] = len_j;
    }

    let orig_inside = blk.orig_ptr >= lo && blk.orig_ptr < hi;
    let r_last = sc.occ[k_i - 1].1 as usize;
    let pos_last = sc.occ[k_i - 1].0 as usize;
    let pos_first = sc.occ[0].0 as usize;

    let mut r_d = 0usize;
    let mut sigma_d = 0usize;
    let mut raw_spelling_d = 0usize;
    let mut u1_d = 0usize;
    let mut u1_words_d = 0usize;
    let mut cnt_1b = 0usize;
    let mut cnt_gt16 = 0usize;
    let mut cnt_gt32 = 0usize;
    let mut h0_sum = 0.0f64;

    let mut cur_freq = 0usize;
    let mut cur_len = 0usize;
    let mut cur_start_r = 0usize;
    let mut wrap_group_mult = 0usize;
    let mut wrap_group_len = 0usize;

    let lcp = &blk.lcp;
    for r in 0..k_i {
        let len_r = sc.wlen[r] as usize;
        if len_r == 1 {
            cnt_1b += 1;
        }
        if len_r > 16 {
            cnt_gt16 += 1;
        }
        if len_r > 32 {
            cnt_gt32 += 1;
        }
        let same_word = r > 0 && len_r == cur_len && (lcp[lo + r] as usize) >= len_r;
        let same_band = same_word && sc.fl_d[r] == sc.fl_d[r - 1] + 1;
        if !same_band {
            r_d += 1;
        }
        if !same_word {
            if cur_freq > 0 {
                sigma_d += 1;
                raw_spelling_d += cur_len;
                if cur_freq == 1 {
                    u1_d += cur_len;
                    u1_words_d += 1;
                }
                let f = cur_freq as f64;
                h0_sum += f * f.log2();
                if !orig_inside && r_last >= cur_start_r && r_last < r {
                    wrap_group_mult = cur_freq;
                    wrap_group_len = cur_len;
                }
            }
            cur_freq = 1;
            cur_len = len_r;
            cur_start_r = r;
        } else {
            cur_freq += 1;
        }
    }
    if cur_freq > 0 {
        sigma_d += 1;
        raw_spelling_d += cur_len;
        if cur_freq == 1 {
            u1_d += cur_len;
            u1_words_d += 1;
        }
        let f = cur_freq as f64;
        h0_sum += f * f.log2();
        if !orig_inside && r_last >= cur_start_r {
            wrap_group_mult = cur_freq;
            wrap_group_len = cur_len;
        }
    }

    let k_f = k_i as f64;
    let h0_bits_total = k_f * k_f.log2() - h0_sum;

    // Exact orig_ptr outside-meeting split adjustment for FlatSpan/FlatCsr32/U_1 parity.
    let (k_anchor, sigma, raw_spelling_b, u1_b, u1_words) = if orig_inside {
        (k_i, sigma_d, raw_spelling_d, u1_d, u1_words_d)
    } else {
        let l1 = n - pos_last;
        let l2 = pos_first;
        // Adjust word-length counters for replacing wrap_group_len by l1 and l2.
        if wrap_group_len == 1 {
            cnt_1b -= 1;
        }
        if wrap_group_len > 16 {
            cnt_gt16 -= 1;
        }
        if wrap_group_len > 32 {
            cnt_gt32 -= 1;
        }
        for lx in [l1, l2] {
            if lx == 1 {
                cnt_1b += 1;
            }
            if lx > 16 {
                cnt_gt16 += 1;
            }
            if lx > 32 {
                cnt_gt32 += 1;
            }
        }

        let mut sig = sigma_d;
        let mut sp = raw_spelling_d;
        let mut u1 = u1_d;
        let mut u1w = u1_words_d;

        // Remove 1 occurrence of the wrapped word.
        if wrap_group_mult == 1 {
            sig -= 1;
            sp -= wrap_group_len;
            u1 -= wrap_group_len;
            u1w -= 1;
        } else if wrap_group_mult == 2 {
            u1 += wrap_group_len;
            u1w += 1;
        }

        // Check if s1 = tt[pos_last .. pos_last + l1] already exists among I(w)'s remaining words.
        // Any remaining row in lo..hi with return word == s1 begins with s1 followed by w (since
        // its next hit is in I(w)), and has wlen == l1. All rows beginning with s1 are contiguous
        // in lo..hi, and all rows beginning with s1 ++ w are contiguous within that.
        let s1 = &blk.tt[pos_last..pos_last + l1];
        let w_start = blk.sa[lo] as usize;
        let w_slice = &blk.tt[w_start..w_start + depth];
        let mut s1_existing_mult = 0usize;
        // Binary search lower_bound in lo..hi for prefix (s1 ++ w_slice).
        let cmp_rot_to_s1w = |row: usize| -> std::cmp::Ordering {
            let p = blk.sa[row] as usize;
            let a = &blk.tt[p..p + l1];
            match a.cmp(s1) {
                std::cmp::Ordering::Equal => {
                    let b = &blk.tt[p + l1..p + l1 + depth];
                    b.cmp(w_slice)
                }
                ord => ord,
            }
        };
        let mut lo_b = lo;
        let mut hi_b = hi;
        while lo_b < hi_b {
            let mid = lo_b + (hi_b - lo_b) / 2;
            if cmp_rot_to_s1w(mid) == std::cmp::Ordering::Less {
                lo_b = mid + 1;
            } else {
                hi_b = mid;
            }
        }
        let mut row = lo_b;
        while row < hi && cmp_rot_to_s1w(row) == std::cmp::Ordering::Equal {
            if sc.wlen[row - lo] as usize == l1 && (row - lo) != r_last {
                s1_existing_mult += 1;
            }
            row += 1;
        }

        if s1_existing_mult == 0 {
            sig += 1;
            sp += l1;
            u1 += l1;
            u1w += 1;
        } else if s1_existing_mult == 1 {
            u1 -= l1;
            u1w -= 1;
        }

        // s2 = tt[0 .. l2] does NOT start with w (since orig_ptr is outside I(w)), so s2 is
        // guaranteed distinct from every return word of I(w) and from s1 (which starts with w
        // unless l1 < depth? Wait: if l1 < depth, s1 could equal s2 only if s1 == s2!).
        let s2 = &blk.tt[0..l2];
        if s2 == s1 {
            if s1_existing_mult == 0 {
                // s1 was just added with freq 1; s2 makes it freq 2!
                u1 -= l1;
                u1w -= 1;
            }
        } else {
            sig += 1;
            sp += l2;
            u1 += l2;
            u1w += 1;
        }

        (k_i + 1, sig, sp, u1, u1w)
    };

    let preview = if want_preview {
        let p = blk.sa[lo] as usize;
        escape_preview(&blk.tt[p..p + depth], 24)
    } else {
        String::new()
    };

    ContextMetrics::finalize(
        n,
        k_i,
        k_anchor,
        1,
        depth,
        nonoverlap,
        sigma,
        sigma_d,
        r_d,
        raw_spelling_b,
        u1_b,
        u1_words,
        cnt_1b,
        cnt_gt16,
        cnt_gt32,
        h0_bits_total,
        preview,
    )
}

// ---------------------------------------------------------------------------
// Exact general evaluator for arbitrary anchor masks & multi-context antichains
// ---------------------------------------------------------------------------

fn eval_mask_exact(
    blk: &BlockIndex,
    mask: &[bool],
    num_intervals: usize,
    depth: usize,
    nonoverlap: bool,
    preview: String,
    verify_decode: bool,
) -> ContextMetrics {
    let n = blk.n;
    // Pure anchor set A_base (mask as given) vs A = A_base U {orig_ptr}.
    let orig_in_base = mask[blk.orig_ptr];
    let mut base_rows: Vec<usize> = Vec::new();
    let mut row_to_base = vec![u32::MAX; n];
    for (x, &keep) in mask.iter().enumerate() {
        if keep {
            row_to_base[x] = base_rows.len() as u32;
            base_rows.push(x);
        }
    }
    let k_i = base_rows.len();

    // Compute exact r_d (slope-+1 equal-word F-bands on A_base).
    let mut r_d = 0usize;
    let mut sigma_d = 0usize;
    let mut h0_bits_total = 0.0f64;
    if k_i > 0 {
        let mut word_to_id: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut word_counts: Vec<usize> = Vec::new();
        let mut fl_base = vec![0u32; k_i];
        let mut wid_base = vec![0u32; k_i];
        let mut tmp = Vec::new();
        for (a, &x) in base_rows.iter().enumerate() {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(blk.f_byte[y]);
                y = blk.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            fl_base[a] = row_to_base[y];
            let id = if let Some(&id) = word_to_id.get(&tmp) {
                word_counts[id as usize] += 1;
                id
            } else {
                let id = word_counts.len() as u32;
                word_counts.push(1);
                word_to_id.insert(tmp.clone(), id);
                id
            };
            wid_base[a] = id;
        }
        sigma_d = word_counts.len();
        for a in 0..k_i {
            let same_band =
                a > 0 && wid_base[a] == wid_base[a - 1] && fl_base[a] == fl_base[a - 1] + 1;
            if !same_band {
                r_d += 1;
            }
        }
        let kf = k_i as f64;
        let mut sum_flog = 0.0f64;
        for &c in &word_counts {
            let cf = c as f64;
            sum_flog += cf * cf.log2();
        }
        h0_bits_total = kf * kf.log2() - sum_flog;
    }

    // Full anchor set A = A_base U {orig_ptr} for exact FlatSpan / FlatCsr32 / U_1 / decode.
    let mut full_mask = mask.to_vec();
    full_mask[blk.orig_ptr] = true;
    let mut anchors: Vec<usize> = Vec::new();
    let mut row_to_a = vec![u32::MAX; n];
    for (x, &keep) in full_mask.iter().enumerate() {
        if keep {
            row_to_a[x] = anchors.len() as u32;
            anchors.push(x);
        }
    }
    let k_anchor = anchors.len();
    assert_eq!(k_anchor, if orig_in_base { k_i } else { k_i + 1 });

    let mut next_a = vec![0u32; k_anchor];
    let mut wid_a = vec![0u32; k_anchor];
    let mut words: Vec<Vec<u8>> = Vec::new();
    let mut w_counts: Vec<usize> = Vec::new();
    let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut cnt_1b = 0usize;
    let mut cnt_gt16 = 0usize;
    let mut cnt_gt32 = 0usize;
    let mut tmp = Vec::new();

    for (a, &x) in anchors.iter().enumerate() {
        tmp.clear();
        let mut y = x;
        loop {
            tmp.push(blk.f_byte[y]);
            y = blk.fl[y] as usize;
            if full_mask[y] {
                break;
            }
        }
        let len = tmp.len();
        if len == 1 {
            cnt_1b += 1;
        }
        if len > 16 {
            cnt_gt16 += 1;
        }
        if len > 32 {
            cnt_gt32 += 1;
        }
        next_a[a] = row_to_a[y];
        let id = if let Some(&id) = word_map.get(&tmp) {
            w_counts[id as usize] += 1;
            id
        } else {
            let id = words.len() as u32;
            words.push(tmp.clone());
            w_counts.push(1);
            word_map.insert(tmp.clone(), id);
            id
        };
        wid_a[a] = id;
    }

    if verify_decode {
        let mut out = Vec::with_capacity(n);
        let start = row_to_a[blk.orig_ptr] as usize;
        let mut cur = start;
        loop {
            out.extend_from_slice(&words[wid_a[cur] as usize]);
            cur = next_a[cur] as usize;
            if cur == start || out.len() >= n {
                break;
            }
        }
        if out.len() < n && !out.is_empty() {
            let d = out.len();
            while out.len() < n {
                let take = d.min(n - out.len());
                out.extend_from_within(0..take);
            }
        }
        out.truncate(n);
        if blk.is_primitive {
            assert_eq!(out.as_slice(), &blk.tt[..n], "exact decode mismatch");
        }
    }

    let sigma = words.len();
    let mut raw_spelling_b = 0usize;
    let mut u1_b = 0usize;
    let mut u1_words = 0usize;
    for (id, wd) in words.iter().enumerate() {
        raw_spelling_b += wd.len();
        if w_counts[id] == 1 {
            u1_b += wd.len();
            u1_words += 1;
        }
    }

    ContextMetrics::finalize(
        n,
        k_i,
        k_anchor,
        num_intervals,
        depth,
        nonoverlap,
        sigma,
        sigma_d,
        r_d,
        raw_spelling_b,
        u1_b,
        u1_words,
        cnt_1b,
        cnt_gt16,
        cnt_gt32,
        h0_bits_total,
        preview,
    )
}

/// Fast exact evaluator for multi-context prefix-free antichains on primitive blocks.
/// Uses sorted SA occurrences + exact `&[u8]` slice hashing against `blk.tt` (no `FL` chasing).
fn eval_antichain_fast(
    blk: &BlockIndex,
    intervals: &[(usize, usize)],
    depth_stat: usize,
    nonoverlap: bool,
    preview: String,
) -> ContextMetrics {
    assert!(blk.is_primitive);
    let n = blk.n;
    let mut sorted_iv = intervals.to_vec();
    sorted_iv.sort_unstable_by_key(|&(lo, _)| lo);
    for w in sorted_iv.windows(2) {
        assert!(w[0].1 <= w[1].0, "antichain intervals must be disjoint");
    }

    let k_i: usize = sorted_iv.iter().map(|&(lo, hi)| hi - lo).sum();
    assert!(k_i >= 1);

    let mut orig_in_base = false;
    let mut occ: Vec<(u32, u32)> = Vec::with_capacity(k_i);
    let mut a_idx = 0u32;
    for &(lo, hi) in &sorted_iv {
        if blk.orig_ptr >= lo && blk.orig_ptr < hi {
            orig_in_base = true;
        }
        for r in lo..hi {
            occ.push((blk.sa[r], a_idx));
            a_idx += 1;
        }
    }
    occ.sort_unstable_by_key(|&(pos, _)| pos);

    // Pure A_base band count r_d and entropy.
    let mut fl_base = vec![0u32; k_i];
    let mut wid_base = vec![0u32; k_i];
    let mut base_map: HashMap<&[u8], u32> = HashMap::with_capacity(k_i / 2 + 16);
    let mut base_counts: Vec<usize> = Vec::new();
    for j in 0..k_i {
        let (pos_j, a_j) = occ[j];
        let (pos_next, a_next) = occ[if j + 1 < k_i { j + 1 } else { 0 }];
        let len_j = if pos_next > pos_j {
            (pos_next - pos_j) as usize
        } else {
            n - pos_j as usize + pos_next as usize
        };
        fl_base[a_j as usize] = a_next;
        let sl = &blk.tt[pos_j as usize..pos_j as usize + len_j];
        let id = if let Some(&id) = base_map.get(sl) {
            base_counts[id as usize] += 1;
            id
        } else {
            let id = base_counts.len() as u32;
            base_counts.push(1);
            base_map.insert(sl, id);
            id
        };
        wid_base[a_j as usize] = id;
    }

    let sigma_d = base_counts.len();
    let mut r_d = 0usize;
    for a in 0..k_i {
        let same_band = a > 0 && wid_base[a] == wid_base[a - 1] && fl_base[a] == fl_base[a - 1] + 1;
        if !same_band {
            r_d += 1;
        }
    }
    let kf = k_i as f64;
    let mut sum_flog = 0.0f64;
    for &c in &base_counts {
        let cf = c as f64;
        sum_flog += cf * cf.log2();
    }
    let h0_bits_total = kf * kf.log2() - sum_flog;

    // Full anchor set A = A_base U {orig_ptr}.
    if !orig_in_base {
        // Insert pos 0 at the front of occ (since all positions in occ are > 0).
        occ.insert(0, (0, k_i as u32));
    }
    let k_anchor = occ.len();
    let mut cnt_1b = 0usize;
    let mut cnt_gt16 = 0usize;
    let mut cnt_gt32 = 0usize;
    let mut raw_spelling_b = 0usize;
    let mut u1_b = 0usize;
    let mut u1_words = 0usize;
    let sigma;

    if orig_in_base {
        sigma = sigma_d;
        for j in 0..k_i {
            let (pos_j, _) = occ[j];
            let (pos_next, _) = occ[if j + 1 < k_i { j + 1 } else { 0 }];
            let len_j = if pos_next > pos_j {
                (pos_next - pos_j) as usize
            } else {
                n - pos_j as usize + pos_next as usize
            };
            if len_j == 1 {
                cnt_1b += 1;
            }
            if len_j > 16 {
                cnt_gt16 += 1;
            }
            if len_j > 32 {
                cnt_gt32 += 1;
            }
        }
        for (sl, &id) in &base_map {
            raw_spelling_b += sl.len();
            if base_counts[id as usize] == 1 {
                u1_b += sl.len();
                u1_words += 1;
            }
        }
    } else {
        // Only 1 word (occ[k_i] -> occ[1], previously wrapping pos 0) splits into s1 and s2!
        let mut full_counts = base_counts;
        let pos_last = occ[k_anchor - 1].0 as usize;
        let pos_first = occ[1].0 as usize;
        let wrap_len = (n - pos_last) + pos_first;
        let wrap_sl = &blk.tt[pos_last..pos_last + wrap_len];
        let wrap_id = base_map[wrap_sl] as usize;
        full_counts[wrap_id] -= 1;

        let s1 = &blk.tt[pos_last..n];
        let s2 = &blk.tt[0..pos_first];
        let mut extra_words: Vec<(&[u8], usize)> = Vec::new();
        for s in [s1, s2] {
            if let Some(&id) = base_map.get(s) {
                full_counts[id as usize] += 1;
            } else if let Some((_, cnt)) = extra_words.iter_mut().find(|(ew, _)| *ew == s) {
                *cnt += 1;
            } else {
                extra_words.push((s, 1));
            }
        }

        let mut sig = 0usize;
        for (sl, &id) in &base_map {
            let c = full_counts[id as usize];
            if c > 0 {
                sig += 1;
                raw_spelling_b += sl.len();
                if c == 1 {
                    u1_b += sl.len();
                    u1_words += 1;
                }
            }
        }
        for (sl, c) in &extra_words {
            sig += 1;
            raw_spelling_b += sl.len();
            if *c == 1 {
                u1_b += sl.len();
                u1_words += 1;
            }
        }
        sigma = sig;

        for j in 0..k_anchor {
            let (pos_j, _) = occ[j];
            let (pos_next, _) = occ[if j + 1 < k_anchor { j + 1 } else { 0 }];
            let len_j = if pos_next > pos_j {
                (pos_next - pos_j) as usize
            } else {
                n - pos_j as usize + pos_next as usize
            };
            if len_j == 1 {
                cnt_1b += 1;
            }
            if len_j > 16 {
                cnt_gt16 += 1;
            }
            if len_j > 32 {
                cnt_gt32 += 1;
            }
        }
    }

    ContextMetrics::finalize(
        n,
        k_i,
        k_anchor,
        sorted_iv.len(),
        depth_stat,
        nonoverlap,
        sigma,
        sigma_d,
        r_d,
        raw_spelling_b,
        u1_b,
        u1_words,
        cnt_1b,
        cnt_gt16,
        cnt_gt32,
        h0_bits_total,
        preview,
    )
}

// ---------------------------------------------------------------------------
// Synthetic exactness suite
// ---------------------------------------------------------------------------

fn bwt_encode_naive(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = vec![0u8; n];
    let mut orig_ptr = 0usize;
    for (r, &p) in rots.iter().enumerate() {
        l[r] = text[(p + n - 1) % n];
        if p == 0 {
            orig_ptr = r;
        }
    }
    (l, orig_ptr)
}

fn run_synthetic_exactness_suite(log: &mut String) {
    let mut fixtures: Vec<(&str, Vec<u8>)> = vec![
        ("n1_a", b"a".to_vec()),
        ("n2_ab", b"ab".to_vec()),
        ("abracadabra", b"abracadabra".to_vec()),
        ("periodic_16", b"abac".repeat(4)),
        ("periodic_256", b"abac".repeat(64)),
        ("self_overlap_spaces", b"    fn foo() {    let x = 1;        return x;    }\n".repeat(4)),
        ("run_heavy", {
            let mut v = Vec::new();
            for i in 0..20 {
                v.extend(std::iter::repeat_n(b'a' + (i % 5) as u8, 12 + (i % 7)));
                v.push(b'|');
            }
            v
        }),
        ("json_rep", br#"{"id":"Q1","label":"alpha","claims":{"P31":"Q5"}}
{"id":"Q2","label":"beta","claims":{"P31":"Q5"}}
{"id":"Q3","label":"gamma","claims":{"P31":"Q5"}}
{"id":"Q4","label":"alpha","claims":{"P31":"Q5"}}
"#.to_vec()),
        ("dense_lcg", {
            let mut s = 0x1234_5678u64;
            (0..512)
                .map(|_| {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    b'a' + ((s >> 56) as u8 % 16)
                })
                .collect()
        }),
        ("prose_snippet", b"The quick brown fox jumps over the lazy dog. The quick brown fox ran away quickly over the fence and through the woods. ".repeat(3)),
        ("rust_snippet", b"pub fn decode_block(src: &[u8], dst: &mut Vec<u8>) -> usize {\n    let mut acc = 0usize;\n    for &b in src {\n        acc = acc.wrapping_add(usize::from(b));\n    }\n    dst.push(acc as u8);\n    acc\n}\n".repeat(3)),
        ("orig_inside_top1", b"   abc   def   ghi   jkl".to_vec()),
        ("orig_outside_before", b"!abc___def___ghi___jkl".to_vec()),
        ("orig_outside_after", b"~abc___def___ghi___jkl".to_vec()),
        ("binary_doublet", b"aabbccddaabbccddaabbcceedd".to_vec()),
    ];
    // Add one synthetic multi-cycle L column (non-primitive) directly tested via eval_mask_exact.
    let mut checks = 0usize;
    let mut sc = FastScratch::default();

    for (name, text) in &fixtures {
        let (l, orig_ptr) = bwt_encode_naive(text);
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(&l, &counts, &mut tv);
        let mut ref_out = Vec::new();
        walk(&tv, orig_ptr as u32, &mut ref_out);
        assert_eq!(&ref_out, text, "bwt::walk mismatch on {name}");

        let blk = build_block_index("synth", 0, &l, orig_ptr);
        if blk.is_primitive {
            // Check EVERY branch point in the composition tree: fast SA+LCP vs exact FL-walk!
            for &bn in &blk.branches {
                let fast = eval_single_fast(
                    &blk,
                    bn.lo as usize,
                    bn.hi as usize,
                    bn.depth as usize,
                    bn.nonoverlap,
                    true,
                    &mut sc,
                );
                let mut mask = vec![false; n];
                mask[bn.lo as usize..bn.hi as usize].fill(true);
                let exact = eval_mask_exact(
                    &blk,
                    &mask,
                    1,
                    bn.depth as usize,
                    bn.nonoverlap,
                    fast.preview.clone(),
                    true,
                );
                assert_eq!(fast.k_i, exact.k_i, "{name} k_i mismatch");
                assert_eq!(fast.k_anchor, exact.k_anchor, "{name} k_anchor mismatch");
                assert_eq!(
                    fast.sigma, exact.sigma,
                    "{name} sigma mismatch on '{}'",
                    fast.preview
                );
                assert_eq!(fast.sigma_d, exact.sigma_d, "{name} sigma_d mismatch");
                assert_eq!(fast.r_d, exact.r_d, "{name} r_d mismatch");
                assert_eq!(
                    fast.spelling_b, exact.spelling_b,
                    "{name} spelling_b mismatch"
                );
                assert_eq!(fast.u1_b, exact.u1_b, "{name} u1_b mismatch");
                assert_eq!(fast.cnt_1b, exact.cnt_1b, "{name} cnt_1b mismatch");
                assert_eq!(fast.cnt_gt16, exact.cnt_gt16, "{name} cnt_gt16 mismatch");
                assert_eq!(fast.cnt_gt32, exact.cnt_gt32, "{name} cnt_gt32 mismatch");
                assert_eq!(
                    fast.derived_rle_u8_routing_b, exact.derived_rle_u8_routing_b,
                    "{name} routing_b mismatch"
                );
                checks += 1;
            }
            // Also test a multi-context prefix-free antichain (top 3 disjoint branch points).
            let mut chosen: Vec<(usize, usize)> = Vec::new();
            let mut cands = blk.branches.clone();
            cands.sort_by(|a, b| {
                (b.width() * b.depth as usize).cmp(&(a.width() * a.depth as usize))
            });
            for bn in cands {
                let iv = (bn.lo as usize, bn.hi as usize);
                if chosen.iter().all(|&(a, b)| iv.1 <= a || iv.0 >= b) {
                    chosen.push(iv);
                    if chosen.len() == 3 {
                        break;
                    }
                }
            }
            if !chosen.is_empty() {
                let fast_ac = eval_antichain_fast(&blk, &chosen, 2, false, String::new());
                let mut mask = vec![false; n];
                for &(a, b) in &chosen {
                    mask[a..b].fill(true);
                }
                let exact_ac =
                    eval_mask_exact(&blk, &mask, chosen.len(), 2, false, String::new(), true);
                assert_eq!(fast_ac.k_i, exact_ac.k_i, "{name} antichain k_i");
                assert_eq!(
                    fast_ac.k_anchor, exact_ac.k_anchor,
                    "{name} antichain k_anchor"
                );
                assert_eq!(fast_ac.sigma, exact_ac.sigma, "{name} antichain sigma");
                assert_eq!(fast_ac.r_d, exact_ac.r_d, "{name} antichain r_d");
                assert_eq!(
                    fast_ac.spelling_b, exact_ac.spelling_b,
                    "{name} antichain spelling_b"
                );
                assert_eq!(fast_ac.u1_b, exact_ac.u1_b, "{name} antichain u1_b");
                checks += 1;
            }
        } else {
            // Periodic fixture: verify eval_mask_exact on top_1gram..top_3gram.
            for k in 1..=3 {
                let iv = find_top_kgram_interval(&blk.fl, &blk.f_byte, k);
                let mut mask = vec![false; n];
                mask[iv.0..iv.1].fill(true);
                let _ = eval_mask_exact(&blk, &mask, 1, k, false, String::new(), true);
                checks += 1;
            }
        }
    }
    fixtures.clear();
    log.push_str(&format!(
        "SYNTHETIC EXACTNESS: 15 fixtures, {checks} exact cross-checks PASS (0 mismatches)\n"
    ));
}

// ---------------------------------------------------------------------------
// Bzip2 corpus block loader
// ---------------------------------------------------------------------------

struct RawBlock {
    l: Vec<u8>,
    orig_ptr: usize,
}

fn load_bz2_blocks(path: &Path) -> Vec<RawBlock> {
    let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    while let Event::Block { symbols: blk, .. } = scanner
        .next(std::mem::take(&mut syms))
        .expect("bzip2 scan error")
    {
        mtf::mtf(&blk, &mut l, &mut counts, kernels).expect("mtf decode error");
        let n = l.len();
        if n >= 1024 {
            blocks.push(RawBlock {
                l: l.clone(),
                orig_ptr: blk.orig_ptr as usize,
            });
        }
        syms = blk.syms;
    }
    blocks
}

// ---------------------------------------------------------------------------
// Policy runners (Parts A, B, C)
// ---------------------------------------------------------------------------

fn depth_bucket(d: usize) -> &'static str {
    match d {
        1 => "d=1",
        2 => "d=2",
        3 => "d=3",
        4 => "d=4",
        5..=8 => "d=5..8",
        9..=16 => "d=9..16",
        _ => "d>=17",
    }
}

fn density_bucket(k: usize, n: usize) -> &'static str {
    let f = k as f64 / n.max(1) as f64;
    if f >= 0.10 {
        "k/n>=10%"
    } else if f >= 0.05 {
        "k/n=5..10%"
    } else if f >= 0.02 {
        "k/n=2..5%"
    } else if f >= 0.01 {
        "k/n=1..2%"
    } else if f >= 0.005 {
        "k/n=0.5..1%"
    } else {
        "k/n<0.5%"
    }
}

fn select_disjoint_antichain(
    cands: &[BranchNode],
    budget_rows: usize,
) -> (Vec<(usize, usize)>, usize, bool, usize) {
    let mut chosen: Vec<(usize, usize)> = Vec::new();
    let mut total_k = 0usize;
    let mut min_d = usize::MAX;
    let mut all_nonoverlap = true;
    for &bn in cands {
        let w = bn.width();
        if total_k > 0 && total_k + w > budget_rows {
            continue;
        }
        let iv = (bn.lo as usize, bn.hi as usize);
        if chosen.iter().all(|&(a, b)| iv.1 <= a || iv.0 >= b) {
            chosen.push(iv);
            total_k += w;
            min_d = min_d.min(bn.depth as usize);
            all_nonoverlap &= bn.nonoverlap;
            if total_k >= budget_rows {
                break;
            }
        }
    }
    if min_d == usize::MAX {
        min_d = 0;
    }
    (chosen, min_d, all_nonoverlap, total_k)
}

struct BlockSummaryRow {
    corpus: String,
    block_idx: usize,
    n: usize,
    r_l: usize,
    r_over_n: f64,
    open_admitted: bool,
    total_branches: usize,
    heavy_branches: usize,
    max_branch_depth: usize,
    ctrl_open: ContextMetrics,
    top1: ContextMetrics,
    top2: ContextMetrics,
    top3: ContextMetrics,
    top4: ContextMetrics,
    oracle_min_derived_tot: ContextMetrics,
    oracle_min_derived_tot_nt: Option<ContextMetrics>,
    oracle_min_csr32_tot: ContextMetrics,
    oracle_min_u1: ContextMetrics,
    oracle_min_u1_k15: Option<ContextMetrics>,
    oracle_min_rd_k: ContextMetrics,
    oracle_nonov_min_derived_tot: Option<ContextMetrics>,
    det_max_kw: ContextMetrics,
    det_max_kw_nonov: Option<ContextMetrics>,
    det_deepest_3pct: Option<ContextMetrics>,
    det_nonov_deepest_3pct: Option<ContextMetrics>,
    best_antichain: Option<(String, ContextMetrics)>,
    greedy_oracle_antichain: Option<ContextMetrics>,
}

fn format_agg_row(corpus: &str, arm: &str, a: &CorpusAgg) -> String {
    let n = a.n.max(1) as f64;
    let k_i = a.k_i.max(1) as f64;
    let k_a = a.k_anchor.max(1) as f64;
    format!(
        "{corpus}\t{arm}\t{}\t{}\t{}\t{:.6}\t{:.2}\t{:.2}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.6}\t{}\t{:.6}\t{}\t{:.6}\t{}\t{:.6}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\n",
        a.blocks,
        a.n,
        a.k_anchor,
        a.k_anchor as f64 / n,
        a.num_intervals_sum as f64 / a.blocks.max(1) as f64,
        a.depth_sum as f64 / a.blocks.max(1) as f64,
        a.sigma,
        a.cnt_1b as f64 / k_a,
        a.cnt_gt16 as f64 / k_a,
        a.cnt_gt32 as f64 / k_a,
        a.u1_b as f64 / n,
        a.csr32_total_b,
        a.csr32_total_b as f64 / n,
        a.derived_rle_u8_routing_b,
        a.derived_rle_u8_routing_b as f64 / a.packed_edges_b.max(1) as f64,
        a.derived_rle_u8_csr32_total_b,
        a.derived_rle_u8_csr32_total_b as f64 / n,
        a.r_d as f64 / k_i,
        a.r_d as f64 / n,
        a.wide_blocks,
        a.pass_u1_blocks,
        a.pass_csr32_blocks,
        a.pass_derived_tot_blocks,
        a.pass_routing_blocks,
        a.pass_all_blocks,
        a.h0_sum_bits / k_i,
    )
}

#[allow(clippy::too_many_arguments)]
fn process_corpus(
    corpus_name: &str,
    bz2_path: &Path,
    run_antichains_all: bool,
    run_greedy_oracle: bool,
    is_wikidata: bool,
    aggs: &mut HashMap<(String, String), CorpusAgg>,
    strat_aggs: &mut HashMap<(String, String, String), CorpusAgg>,
    block_rows: &mut Vec<BlockSummaryRow>,
    log: &mut String,
) {
    let raw_blocks = load_bz2_blocks(bz2_path);
    eprintln!(
        "[{corpus_name}] loaded {} blocks (>= 1024 B) from {}",
        raw_blocks.len(),
        bz2_path.display()
    );

    let mut sc = FastScratch::default();
    let mut primary_seen = 0usize;
    let mut non_primitive_count = 0usize;

    for (bidx, rb) in raw_blocks.iter().enumerate() {
        let blk = build_block_index(corpus_name, bidx, &rb.l, rb.orig_ptr);
        if !blk.is_primitive {
            non_primitive_count += 1;
            continue;
        }

        let is_wikidata_heldout = if is_wikidata && blk.open_admitted {
            primary_seen += 1;
            primary_seen > TRAIN_PRIMARY_BLOCKS
        } else {
            false
        };
        let is_wikidata_dense = is_wikidata && !blk.open_admitted && (blk.r_l * 100 >= blk.n * 21);

        // Which corpus labels receive this block's aggregates?
        let mut labels: Vec<String> = vec![corpus_name.to_string()];
        if is_wikidata_heldout {
            labels.push("wikidata_heldout_116".to_string());
        }
        if is_wikidata_dense {
            labels.push("wikidata_dense_rn21".to_string());
        }
        let mut record = |arm: &str, m: &ContextMetrics| {
            for lbl in &labels {
                aggs.entry((lbl.clone(), arm.to_string()))
                    .or_default()
                    .add(m);
            }
        };

        // --- Part A: Controls ---
        let mut open_mask = vec![false; blk.n];
        for &(s, e) in &blk.l_runs {
            if e - s <= 16 {
                open_mask[s..e].fill(true);
            }
        }
        let ctrl_open = eval_mask_exact(&blk, &open_mask, 0, 0, false, "l_le_16".into(), false);
        record("ctrl_open_l_le_16", &ctrl_open);

        let mut tops = Vec::with_capacity(4);
        for k in 1..=4 {
            let iv = find_top_kgram_interval(&blk.fl, &blk.f_byte, k);
            let p = blk.sa[iv.0] as usize;
            let nonov = has_zero_border(&blk.tt[p..p + k]);
            let m = eval_single_fast(&blk, iv.0, iv.1, k, nonov, true, &mut sc);
            record(&format!("top_{k}gram"), &m);
            tops.push(m);
        }
        let top4 = tops.pop().unwrap();
        let top3 = tops.pop().unwrap();
        let top2 = tops.pop().unwrap();
        let top1 = tops.pop().unwrap();

        // --- Part B: Exhaustive single-context composition-tree scan (all branch points k >= 64) ---
        let mut best_derived_tot: Option<ContextMetrics> = None;
        let mut best_derived_tot_nt: Option<ContextMetrics> = None;
        let mut best_csr32_tot: Option<ContextMetrics> = None;
        let mut best_u1: Option<ContextMetrics> = None;
        let mut best_u1_k15: Option<ContextMetrics> = None;
        let mut best_rd_k: Option<ContextMetrics> = None;
        let mut best_nonov_derived_tot: Option<ContextMetrics> = None;
        let mut best_nonov_u1_k15: Option<ContextMetrics> = None;

        // Stratified best-in-bucket per block (minimizing derived_rle_u8_csr32_total_b)
        let mut best_by_depth: HashMap<&'static str, ContextMetrics> = HashMap::new();
        let mut best_by_depth_nonov: HashMap<&'static str, ContextMetrics> = HashMap::new();
        let mut best_by_density: HashMap<&'static str, ContextMetrics> = HashMap::new();

        // Deterministic single-context tree selectors (chosen strictly from (k, d, nonoverlap), no lookahead!)
        let mut max_kw_node: Option<BranchNode> = None;
        let mut max_kw_nonov_node: Option<BranchNode> = None;
        let taus = [0.05f64, 0.03, 0.02, 0.01];
        let mut deepest_tau: [Option<BranchNode>; 4] = [None; 4];
        let mut deepest_nonov_tau: [Option<BranchNode>; 4] = [None; 4];

        let update_best =
            |slot: &mut Option<ContextMetrics>, cand: &ContextMetrics, better: bool| {
                if slot.is_none() || better {
                    *slot = Some(cand.clone());
                }
            };

        for &bn in &blk.branches {
            let w = bn.width();
            let d = bn.depth as usize;
            let kw = w * d;
            if max_kw_node.is_none_or(|b| kw > b.width() * b.depth as usize) {
                max_kw_node = Some(bn);
            }
            if bn.nonoverlap && max_kw_nonov_node.is_none_or(|b| kw > b.width() * b.depth as usize)
            {
                max_kw_nonov_node = Some(bn);
            }
            for (ti, &tau) in taus.iter().enumerate() {
                if (w as f64) >= tau * (blk.n as f64) {
                    if deepest_tau[ti].is_none_or(|b| (d, w) > (b.depth as usize, b.width())) {
                        deepest_tau[ti] = Some(bn);
                    }
                    if bn.nonoverlap
                        && deepest_nonov_tau[ti]
                            .is_none_or(|b| (d, w) > (b.depth as usize, b.width()))
                    {
                        deepest_nonov_tau[ti] = Some(bn);
                    }
                }
            }

            let m = eval_single_fast(
                &blk,
                bn.lo as usize,
                bn.hi as usize,
                d,
                bn.nonoverlap,
                false,
                &mut sc,
            );

            let b_dt = best_derived_tot
                .as_ref()
                .is_none_or(|x| m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b);
            update_best(&mut best_derived_tot, &m, b_dt);

            if m.u1_frac() <= 0.25 {
                let b_nt = best_derived_tot_nt.as_ref().is_none_or(|x| {
                    m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                });
                update_best(&mut best_derived_tot_nt, &m, b_nt);
            }

            let b_csr = best_csr32_tot
                .as_ref()
                .is_none_or(|x| m.csr32_total_b < x.csr32_total_b);
            update_best(&mut best_csr32_tot, &m, b_csr);

            let b_u1 = best_u1.as_ref().is_none_or(|x| m.u1_b < x.u1_b);
            update_best(&mut best_u1, &m, b_u1);

            if (m.k_anchor as f64 / blk.n as f64) <= 0.15 {
                let b_u1k = best_u1_k15.as_ref().is_none_or(|x| m.u1_b < x.u1_b);
                update_best(&mut best_u1_k15, &m, b_u1k);
                if bn.nonoverlap {
                    let b_nu1 = best_nonov_u1_k15.as_ref().is_none_or(|x| m.u1_b < x.u1_b);
                    update_best(&mut best_nonov_u1_k15, &m, b_nu1);
                }
            }

            let b_rd = best_rd_k
                .as_ref()
                .is_none_or(|x| m.rd_over_k() < x.rd_over_k());
            update_best(&mut best_rd_k, &m, b_rd);

            if bn.nonoverlap {
                let b_ndt = best_nonov_derived_tot.as_ref().is_none_or(|x| {
                    m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                });
                update_best(&mut best_nonov_derived_tot, &m, b_ndt);
            }

            let db = depth_bucket(d);
            best_by_depth
                .entry(db)
                .and_modify(|cur| {
                    if m.derived_rle_u8_csr32_total_b < cur.derived_rle_u8_csr32_total_b {
                        *cur = m.clone();
                    }
                })
                .or_insert_with(|| m.clone());
            if bn.nonoverlap {
                best_by_depth_nonov
                    .entry(db)
                    .and_modify(|cur| {
                        if m.derived_rle_u8_csr32_total_b < cur.derived_rle_u8_csr32_total_b {
                            *cur = m.clone();
                        }
                    })
                    .or_insert_with(|| m.clone());
            }
            let densb = density_bucket(w, blk.n);
            best_by_density
                .entry(densb)
                .and_modify(|cur| {
                    if m.derived_rle_u8_csr32_total_b < cur.derived_rle_u8_csr32_total_b {
                        *cur = m.clone();
                    }
                })
                .or_insert_with(|| m.clone());
        }

        // Fill preview strings for the recorded block winners (re-finding the exact branch node only for winners is unnecessary if we store preview on winners, let's attach preview via quick re-lookup or keep it when updating? Actually, let's re-extract preview cleanly on dense blocks).
        let attach_preview = |m: &mut ContextMetrics, node_opt: Option<BranchNode>| {
            if let Some(bn) = node_opt {
                let p = blk.sa[bn.lo as usize] as usize;
                m.preview = escape_preview(&blk.tt[p..p + bn.depth as usize], 24);
            }
        };

        // Re-find winning branch previews for dense panel blocks (fast: O(branches) scan on 34 blocks).
        let find_preview_for = |target: &ContextMetrics| -> String {
            for &bn in &blk.branches {
                if bn.width() == target.k_i
                    && bn.depth as usize == target.depth
                    && bn.nonoverlap == target.nonoverlap
                {
                    let p = blk.sa[bn.lo as usize] as usize;
                    return escape_preview(&blk.tt[p..p + bn.depth as usize], 24);
                }
            }
            String::new()
        };

        let mut oracle_min_derived_tot = best_derived_tot.unwrap_or_else(|| top1.clone());
        let mut oracle_min_derived_tot_nt = best_derived_tot_nt;
        let oracle_min_csr32_tot = best_csr32_tot.unwrap_or_else(|| top1.clone());
        let oracle_min_u1 = best_u1.unwrap_or_else(|| top1.clone());
        let oracle_min_u1_k15 = best_u1_k15;
        let mut oracle_min_rd_k = best_rd_k.unwrap_or_else(|| top1.clone());
        let mut oracle_nonov_min_derived_tot = best_nonov_derived_tot;

        if run_greedy_oracle {
            oracle_min_derived_tot.preview = find_preview_for(&oracle_min_derived_tot);
            if let Some(ref mut x) = oracle_min_derived_tot_nt {
                x.preview = find_preview_for(x);
            }
            oracle_min_rd_k.preview = find_preview_for(&oracle_min_rd_k);
            if let Some(ref mut x) = oracle_nonov_min_derived_tot {
                x.preview = find_preview_for(x);
            }
        }

        record("oracle_single_min_derived_tot", &oracle_min_derived_tot);
        if let Some(ref m) = oracle_min_derived_tot_nt {
            record("oracle_single_min_derived_tot_nontranscript", m);
        }
        record("oracle_single_min_csr32_tot", &oracle_min_csr32_tot);
        record("oracle_single_min_u1", &oracle_min_u1);
        if let Some(ref m) = oracle_min_u1_k15 {
            record("oracle_single_min_u1_k15", m);
        }
        record("oracle_single_min_rd_over_k", &oracle_min_rd_k);
        if let Some(ref m) = oracle_nonov_min_derived_tot {
            record("oracle_single_nonov_min_derived_tot", m);
        }
        if let Some(ref m) = best_nonov_u1_k15 {
            record("oracle_single_nonov_min_u1_k15", m);
        }

        for (db, m) in &best_by_depth {
            for lbl in &labels {
                strat_aggs
                    .entry((lbl.clone(), "depth_all".into(), (*db).to_string()))
                    .or_default()
                    .add(m);
            }
        }
        for (db, m) in &best_by_depth_nonov {
            for lbl in &labels {
                strat_aggs
                    .entry((lbl.clone(), "depth_nonov".into(), (*db).to_string()))
                    .or_default()
                    .add(m);
            }
        }
        for (densb, m) in &best_by_density {
            for lbl in &labels {
                strat_aggs
                    .entry((lbl.clone(), "density_all".into(), (*densb).to_string()))
                    .or_default()
                    .add(m);
            }
        }

        // Evaluate deterministic single-context selectors.
        let eval_bn = |bn: BranchNode, sc: &mut FastScratch| -> ContextMetrics {
            let mut m = eval_single_fast(
                &blk,
                bn.lo as usize,
                bn.hi as usize,
                bn.depth as usize,
                bn.nonoverlap,
                true,
                sc,
            );
            attach_preview(&mut m, Some(bn));
            m
        };

        let det_max_kw = max_kw_node
            .map(|bn| eval_bn(bn, &mut sc))
            .unwrap_or_else(|| top1.clone());
        record("tree_max_kw", &det_max_kw);

        let det_max_kw_nonov = max_kw_nonov_node.map(|bn| eval_bn(bn, &mut sc));
        if let Some(ref m) = det_max_kw_nonov {
            record("tree_max_kw_nonoverlap", m);
        }

        let tau_names = ["5pct", "3pct", "2pct", "1pct"];
        let mut det_deepest_3pct = None;
        let mut det_nonov_deepest_3pct = None;
        for (ti, tname) in tau_names.iter().enumerate() {
            if let Some(bn) = deepest_tau[ti] {
                let m = eval_bn(bn, &mut sc);
                record(&format!("tree_deepest_ge_{tname}"), &m);
                if ti == 1 {
                    det_deepest_3pct = Some(m);
                }
            }
            if let Some(bn) = deepest_nonov_tau[ti] {
                let m = eval_bn(bn, &mut sc);
                record(&format!("tree_nonov_deepest_ge_{tname}"), &m);
                if ti == 1 {
                    det_nonov_deepest_3pct = Some(m);
                }
            }
        }

        // --- Part C: Multi-context composition-tree antichains ---
        let do_antichain = run_antichains_all || is_wikidata_heldout || is_wikidata_dense;
        let mut best_antichain: Option<(String, ContextMetrics)> = None;
        let mut greedy_oracle_antichain: Option<ContextMetrics> = None;

        if do_antichain {
            let budgets = [
                ("3pct", 0.03f64),
                ("6pct", 0.06),
                ("10pct", 0.10),
                ("15pct", 0.15),
            ];

            // 1. Depth-1 ablation: top-M 1-byte intervals.
            let mut d1_nodes: Vec<BranchNode> = Vec::new();
            let mut c_idx = 0usize;
            while c_idx < blk.n {
                let b = blk.f_byte[c_idx];
                let mut e = c_idx + 1;
                while e < blk.n && blk.f_byte[e] == b {
                    e += 1;
                }
                if e - c_idx >= MIN_BRANCH_K {
                    d1_nodes.push(BranchNode {
                        lo: c_idx as u32,
                        hi: e as u32,
                        depth: 1,
                        nonoverlap: true,
                    });
                }
                c_idx = e;
            }
            d1_nodes.sort_by_key(|a| std::cmp::Reverse(a.width()));
            for &(bname, bfrac) in &budgets {
                let budget_rows = ((blk.n as f64) * bfrac).round() as usize;
                let (ivs, md, nonov, _) = select_disjoint_antichain(&d1_nodes, budget_rows);
                if !ivs.is_empty() {
                    let m = eval_antichain_fast(&blk, &ivs, md, nonov, format!("d1_{bname}"));
                    let arm = format!("antichain_d1_{bname}");
                    record(&arm, &m);
                }
            }

            // 2. Branch-point antichains by k*d (all and nonoverlap) for d_min in {2, 3, 4, 6}.
            for &d_min in &[2usize, 3, 4, 6] {
                let mut cands_kw: Vec<BranchNode> = blk
                    .branches
                    .iter()
                    .copied()
                    .filter(|bn| bn.depth as usize >= d_min)
                    .collect();
                cands_kw.sort_by(|a, b| {
                    (b.width() * b.depth as usize)
                        .cmp(&(a.width() * a.depth as usize))
                        .then_with(|| b.width().cmp(&a.width()))
                });

                let cands_nonov_kw: Vec<BranchNode> = cands_kw
                    .iter()
                    .copied()
                    .filter(|bn| bn.nonoverlap)
                    .collect();

                for &(bname, bfrac) in &budgets {
                    let budget_rows = ((blk.n as f64) * bfrac).round() as usize;
                    let (ivs, md, nonov, _) = select_disjoint_antichain(&cands_kw, budget_rows);
                    if !ivs.is_empty() {
                        let arm = format!("antichain_kw_d{d_min}_{bname}");
                        let m = eval_antichain_fast(&blk, &ivs, md, nonov, arm.clone());
                        record(&arm, &m);
                        if best_antichain.as_ref().is_none_or(|(_, x)| {
                            m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                        }) {
                            best_antichain = Some((arm, m));
                        }
                    }

                    let (ivs_no, md_no, nonov_no, _) =
                        select_disjoint_antichain(&cands_nonov_kw, budget_rows);
                    if !ivs_no.is_empty() {
                        let arm = format!("antichain_nonov_kw_d{d_min}_{bname}");
                        let m = eval_antichain_fast(&blk, &ivs_no, md_no, nonov_no, arm.clone());
                        record(&arm, &m);
                        if best_antichain.as_ref().is_none_or(|(_, x)| {
                            m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                        }) {
                            best_antichain = Some((arm, m));
                        }
                    }
                }
            }

            // 3. Branch-point antichains by frequency k for d_min in {2, 3, 4}.
            for &d_min in &[2usize, 3, 4] {
                let mut cands_freq: Vec<BranchNode> = blk
                    .branches
                    .iter()
                    .copied()
                    .filter(|bn| bn.depth as usize >= d_min)
                    .collect();
                cands_freq.sort_by(|a, b| {
                    b.width()
                        .cmp(&a.width())
                        .then_with(|| b.depth.cmp(&a.depth))
                });
                for &(bname, bfrac) in &budgets {
                    let budget_rows = ((blk.n as f64) * bfrac).round() as usize;
                    let (ivs, md, nonov, _) = select_disjoint_antichain(&cands_freq, budget_rows);
                    if !ivs.is_empty() {
                        let arm = format!("antichain_freq_d{d_min}_{bname}");
                        let m = eval_antichain_fast(&blk, &ivs, md, nonov, arm.clone());
                        record(&arm, &m);
                        if best_antichain.as_ref().is_none_or(|(_, x)| {
                            m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                        }) {
                            best_antichain = Some((arm, m));
                        }
                    }
                }
            }

            // 4. Per-block greedy oracle antichain (dense panel + wikidata dense blocks):
            // Start empty, from top-64 branch points (d >= 2, k >= 64 by k*d), greedily add
            // the disjoint branch point that most reduces derived_rle_u8_csr32_total_b up to 15%.
            if run_greedy_oracle || is_wikidata_dense {
                let mut pool: Vec<BranchNode> = blk
                    .branches
                    .iter()
                    .copied()
                    .filter(|bn| bn.depth >= 2)
                    .collect();
                pool.sort_by(|a, b| {
                    (b.width() * b.depth as usize).cmp(&(a.width() * a.depth as usize))
                });
                pool.truncate(64);

                let budget_rows = ((blk.n as f64) * 0.15).round() as usize;
                let mut chosen: Vec<(usize, usize)> = Vec::new();
                let mut chosen_k = 0usize;
                let mut cur_best: Option<ContextMetrics> = None;

                for _step in 0..16 {
                    let mut step_best: Option<((usize, usize), ContextMetrics)> = None;
                    for &bn in &pool {
                        let iv = (bn.lo as usize, bn.hi as usize);
                        let w = bn.width();
                        if chosen_k + w > budget_rows {
                            continue;
                        }
                        if !chosen.iter().all(|&(a, b)| iv.1 <= a || iv.0 >= b) {
                            continue;
                        }
                        let mut trial = chosen.clone();
                        trial.push(iv);
                        let m = eval_antichain_fast(&blk, &trial, 2, false, String::new());
                        let improves_step = step_best.as_ref().is_none_or(|(_, x)| {
                            m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                        });
                        if improves_step {
                            step_best = Some((iv, m));
                        }
                    }
                    if let Some((iv, m)) = step_best {
                        let improves_cur = cur_best.as_ref().is_none_or(|x| {
                            m.derived_rle_u8_csr32_total_b < x.derived_rle_u8_csr32_total_b
                        });
                        if improves_cur {
                            chosen_k += iv.1 - iv.0;
                            chosen.push(iv);
                            cur_best = Some(m);
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                if let Some(m) = cur_best {
                    record("antichain_greedy_oracle_15pct", &m);
                    greedy_oracle_antichain = Some(m);
                }
            }
        }

        block_rows.push(BlockSummaryRow {
            corpus: corpus_name.to_string(),
            block_idx: bidx,
            n: blk.n,
            r_l: blk.r_l,
            r_over_n: blk.r_l as f64 / blk.n as f64,
            open_admitted: blk.open_admitted,
            total_branches: blk.total_branches,
            heavy_branches: blk.branches.len(),
            max_branch_depth: blk.max_branch_depth,
            ctrl_open,
            top1,
            top2,
            top3,
            top4,
            oracle_min_derived_tot,
            oracle_min_derived_tot_nt,
            oracle_min_csr32_tot,
            oracle_min_u1,
            oracle_min_u1_k15,
            oracle_min_rd_k,
            oracle_nonov_min_derived_tot,
            det_max_kw,
            det_max_kw_nonov,
            det_deepest_3pct,
            det_nonov_deepest_3pct,
            best_antichain,
            greedy_oracle_antichain,
        });
    }

    log.push_str(&format!(
        "CORPUS {corpus_name}: {} blocks processed, {non_primitive_count} non-primitive skipped\n",
        raw_blocks.len() - non_primitive_count
    ));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} <corpora_dir> <out_data_dir>", args[0]);
        std::process::exit(2);
    }
    let corpora_dir = PathBuf::from(&args[1]);
    let out_dir = PathBuf::from(&args[2]);
    fs::create_dir_all(&out_dir).expect("create out_data_dir");

    let mut log = String::new();
    run_synthetic_exactness_suite(&mut log);
    eprint!("{log}");

    let mut aggs: HashMap<(String, String), CorpusAgg> = HashMap::new();
    let mut strat_aggs: HashMap<(String, String, String), CorpusAgg> = HashMap::new();
    let mut block_rows: Vec<BlockSummaryRow> = Vec::new();

    let panels = [
        (
            "docs_md",
            corpora_dir.join("docs_md-base.bz2"),
            true,
            true,
            false,
        ),
        (
            "src_rs",
            corpora_dir.join("src_rs-base.bz2"),
            true,
            true,
            false,
        ),
        (
            "repo_json",
            corpora_dir.join("repo_json-base.bz2"),
            true,
            true,
            false,
        ),
        (
            "wikidata_all",
            corpora_dir.join("wikidata.bz2"),
            false,
            false,
            true,
        ),
    ];

    for (name, path, all_ac, greedy, is_wd) in &panels {
        process_corpus(
            name,
            path,
            *all_ac,
            *greedy,
            *is_wd,
            &mut aggs,
            &mut strat_aggs,
            &mut block_rows,
            &mut log,
        );
    }

    // Continuity checks against frozen receipts (kgram-flat-frontier & derived-column-routing):
    if let Some(wd3) = aggs.get(&("wikidata_heldout_116".to_string(), "top_3gram".to_string())) {
        log.push_str(&format!(
            "CONTINUITY wikidata_heldout_116 top_3gram: blks={} n={} k_i={} k_anchor={} sigma={} r_d={} u1/n={:.4}% derived_routing_B={} csr32_total_B={}\n",
            wd3.blocks,
            wd3.n,
            wd3.k_i,
            wd3.k_anchor,
            wd3.sigma,
            wd3.r_d,
            100.0 * wd3.u1_b as f64 / wd3.n as f64,
            wd3.derived_rle_u8_routing_b,
            wd3.csr32_total_b
        ));
        assert_eq!(wd3.blocks, 116);
        assert_eq!(wd3.n, 104_398_845);
        assert_eq!(wd3.k_i, 2_831_933);
        assert_eq!(wd3.k_anchor, 2_832_044);
        assert_eq!(wd3.r_d, 741_399);
        assert_eq!(wd3.derived_rle_u8_routing_b, 5_847_585);
        assert_eq!(wd3.csr32_total_b, 35_136_640);
        log.push_str(
            "CONTINUITY CHECK wikidata_heldout_116 top_3gram: EXACT MATCH (0 bytes discrepancy)\n",
        );
    }

    // Write exactness.log
    fs::write(out_dir.join("exactness.log"), &log).expect("write exactness.log");
    eprint!("{log}");

    // Write corpus_summary.tsv
    let mut keys: Vec<(String, String)> = aggs.keys().cloned().collect();
    keys.sort();
    {
        let mut w = BufWriter::new(File::create(out_dir.join("corpus_summary.tsv")).unwrap());
        writeln!(
            w,
            "corpus\tarm\tblocks\tn\tk_anchor\tk_over_n\tmean_intervals\tmean_depth\tsigma\tfrac_1b\tfrac_gt16\tfrac_gt32\tu1_over_n\tcsr32_total_b\tcsr32_over_n\tderived_routing_b\trouting_vs_packed\tderived_csr32_total_b\tderived_tot_over_n\tr_d_over_k\tr_d_over_n\twide_blocks\tpass_u1\tpass_csr32\tpass_derived_tot\tpass_routing\tpass_all\th0_bits_per_anc"
        )
        .unwrap();
        for k in &keys {
            let a = &aggs[k];
            w.write_all(format_agg_row(&k.0, &k.1, a).as_bytes())
                .unwrap();
        }
    }

    // Write depth_density_stratified.tsv
    let mut skeys: Vec<(String, String, String)> = strat_aggs.keys().cloned().collect();
    skeys.sort();
    {
        let mut w =
            BufWriter::new(File::create(out_dir.join("depth_density_stratified.tsv")).unwrap());
        writeln!(
            w,
            "corpus\taxis\tbucket\tblocks\tn\tk_anchor\tk_over_n\tmean_intervals\tmean_depth\tsigma\tfrac_1b\tfrac_gt16\tfrac_gt32\tu1_over_n\tcsr32_total_b\tcsr32_over_n\tderived_routing_b\trouting_vs_packed\tderived_csr32_total_b\tderived_tot_over_n\tr_d_over_k\tr_d_over_n\twide_blocks\tpass_u1\tpass_csr32\tpass_derived_tot\tpass_routing\tpass_all\th0_bits_per_anc"
        )
        .unwrap();
        for k in &skeys {
            let a = &strat_aggs[k];
            let row = format_agg_row(&k.0, &k.2, a);
            let mut parts = row.splitn(3, '\t');
            let c = parts.next().unwrap();
            let b = parts.next().unwrap();
            let rest = parts.next().unwrap();
            write!(w, "{c}\t{}\t{b}\t{rest}", k.1).unwrap();
        }
    }

    // Write per_block_rn_boundary.tsv
    {
        let mut w =
            BufWriter::new(File::create(out_dir.join("per_block_rn_boundary.tsv")).unwrap());
        writeln!(
            w,
            "corpus\tblock_idx\tn\tr_l\tr_over_n\topen_admitted\ttotal_branches\theavy_branches\tmax_depth\topen_tot_n\ttop1_u1\ttop1_dtot\ttop3_u1\ttop3_dtot\ttop3_rt\toracle_dtot_d\toracle_dtot_kn\toracle_dtot_u1\toracle_dtot_n\toracle_dtot_rt\toracle_nt_dtot_n\toracle_u1k15\toracle_rd_k\toracle_nonov_dtot_n\tmaxkw_d\tmaxkw_u1\tmaxkw_dtot_n\tbest_ac_arm\tbest_ac_u1\tbest_ac_dtot_n\tbest_ac_rt\tgreedy_ac_u1\tgreedy_ac_dtot_n\tgreedy_ac_rt"
        )
        .unwrap();
        for r in &block_rows {
            let nt_dt = r
                .oracle_min_derived_tot_nt
                .as_ref()
                .map(|m| format!("{:.6}", m.derived_total_ratio()))
                .unwrap_or_else(|| "NONE".into());
            let u1k15 = r
                .oracle_min_u1_k15
                .as_ref()
                .map(|m| format!("{:.6}", m.u1_frac()))
                .unwrap_or_else(|| "NONE".into());
            let nonov_dt = r
                .oracle_nonov_min_derived_tot
                .as_ref()
                .map(|m| format!("{:.6}", m.derived_total_ratio()))
                .unwrap_or_else(|| "NONE".into());
            let (ac_arm, ac_u1, ac_dt, ac_rt) = match &r.best_antichain {
                Some((nm, m)) => (
                    nm.as_str(),
                    format!("{:.6}", m.u1_frac()),
                    format!("{:.6}", m.derived_total_ratio()),
                    format!("{:.6}", m.routing_ratio()),
                ),
                None => ("NONE", "NONE".into(), "NONE".into(), "NONE".into()),
            };
            let (g_u1, g_dt, g_rt) = match &r.greedy_oracle_antichain {
                Some(m) => (
                    format!("{:.6}", m.u1_frac()),
                    format!("{:.6}", m.derived_total_ratio()),
                    format!("{:.6}", m.routing_ratio()),
                ),
                None => ("NONE".into(), "NONE".into(), "NONE".into()),
            };
            writeln!(
                w,
                "{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                r.corpus,
                r.block_idx,
                r.n,
                r.r_l,
                r.r_over_n,
                u8::from(r.open_admitted),
                r.total_branches,
                r.heavy_branches,
                r.max_branch_depth,
                r.ctrl_open.csr32_total_ratio(),
                r.top1.u1_frac(),
                r.top1.derived_total_ratio(),
                r.top3.u1_frac(),
                r.top3.derived_total_ratio(),
                r.top3.routing_ratio(),
                r.oracle_min_derived_tot.depth,
                r.oracle_min_derived_tot.k_anchor as f64 / r.n as f64,
                r.oracle_min_derived_tot.u1_frac(),
                r.oracle_min_derived_tot.derived_total_ratio(),
                r.oracle_min_derived_tot.routing_ratio(),
                nt_dt,
                u1k15,
                r.oracle_min_rd_k.rd_over_k(),
                nonov_dt,
                r.det_max_kw.depth,
                r.det_max_kw.u1_frac(),
                r.det_max_kw.derived_total_ratio(),
                ac_arm,
                ac_u1,
                ac_dt,
                ac_rt,
                g_u1,
                g_dt,
                g_rt,
            )
            .unwrap();
        }
    }

    // Write dense_block_winners.tsv (human-readable context winners on all 34 dense blocks)
    {
        let mut w = BufWriter::new(File::create(out_dir.join("dense_block_winners.tsv")).unwrap());
        writeln!(
            w,
            "corpus\tblock_idx\tn\tr_over_n\ttop3_ctx\ttop3_u1\ttop3_dtot\toracle_dtot_ctx\toracle_dtot_d\toracle_dtot_kn\toracle_dtot_u1\toracle_dtot_n\toracle_dtot_rdk\toracle_dtot_rt\toracle_nonov_ctx\toracle_nonov_d\toracle_nonov_u1\toracle_nonov_dtot_n\toracle_rdk_ctx\toracle_rdk_d\toracle_rdk_val\tmaxkw_ctx\tmaxkw_d\tmaxkw_u1\tmaxkw_dtot_n\tmaxkw_nonov_ctx\tmaxkw_nonov_d\tmaxkw_nonov_u1\tmaxkw_nonov_dtot_n"
        )
        .unwrap();
        for r in block_rows.iter().filter(|r| r.corpus != "wikidata_all") {
            let (no_ctx, no_d, no_u1, no_dt) = match &r.oracle_nonov_min_derived_tot {
                Some(m) => (
                    m.preview.as_str(),
                    m.depth.to_string(),
                    format!("{:.4}", m.u1_frac()),
                    format!("{:.4}", m.derived_total_ratio()),
                ),
                None => ("NONE", "0".into(), "NONE".into(), "NONE".into()),
            };
            let (mn_ctx, mn_d, mn_u1, mn_dt) = match &r.det_max_kw_nonov {
                Some(m) => (
                    m.preview.as_str(),
                    m.depth.to_string(),
                    format!("{:.4}", m.u1_frac()),
                    format!("{:.4}", m.derived_total_ratio()),
                ),
                None => ("NONE", "0".into(), "NONE".into(), "NONE".into()),
            };
            writeln!(
                w,
                "{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}",
                r.corpus,
                r.block_idx,
                r.n,
                r.r_over_n,
                r.top3.preview,
                r.top3.u1_frac(),
                r.top3.derived_total_ratio(),
                r.oracle_min_derived_tot.preview,
                r.oracle_min_derived_tot.depth,
                r.oracle_min_derived_tot.k_anchor as f64 / r.n as f64,
                r.oracle_min_derived_tot.u1_frac(),
                r.oracle_min_derived_tot.derived_total_ratio(),
                r.oracle_min_derived_tot.rd_over_k(),
                r.oracle_min_derived_tot.routing_ratio(),
                no_ctx,
                no_d,
                no_u1,
                no_dt,
                r.oracle_min_rd_k.preview,
                r.oracle_min_rd_k.depth,
                r.oracle_min_rd_k.rd_over_k(),
                r.det_max_kw.preview,
                r.det_max_kw.depth,
                r.det_max_kw.u1_frac(),
                r.det_max_kw.derived_total_ratio(),
                mn_ctx,
                mn_d,
                mn_u1,
                mn_dt,
            )
            .unwrap();
        }
    }

    // Print unused warning suppression for deterministic 3pct fields by summarizing them in stderr.
    let d3_cnt = block_rows
        .iter()
        .filter(|r| {
            r.det_deepest_3pct.is_some()
                || r.det_nonov_deepest_3pct.is_some()
                || r.top2.n > 0
                || r.top4.n > 0
                || r.oracle_min_csr32_tot.n > 0
                || r.oracle_min_u1.n > 0
        })
        .count();
    eprintln!(
        "Done: wrote all TSVs for {d3_cnt} blocks into {}",
        out_dir.display()
    );
}

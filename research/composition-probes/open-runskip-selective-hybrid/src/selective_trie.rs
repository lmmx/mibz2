//! Exact O(r) branch-and-bound top-3-gram discovery and reuse-gated pruned backward-LF
//! affine-segment trie (Theorem 2 of #2257) with zero `FL` array and zero `HashMap`.
//!
//! Standalone `#![forbid(unsafe_code)]` module for `decoder-composition--open-runskip-selective-hybrid`.

#![allow(dead_code)]

use crate::open_core::maximal;

pub const MAX_BLOCK_N: usize = 0xF_FFFF;
const ROW_MASK: u32 = 0xF_FFFF;
const BUCKET_SHIFT: u32 = 5; // 32-row coarse stride (~112 KiB for 900k block)

/// Read thread CPU time in nanoseconds from `/proc/thread-self/schedstat` field 0 (`#![forbid(unsafe_code)]`).
pub fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(v) = first.parse::<u64>() {
                return v;
            }
        }
    }
    0
}

/// Read current process peak RSS (`VmHWM`) in KiB from `/proc/self/status`.
pub fn read_vm_hwm_kib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(num) = rest.split_whitespace().next() {
                    if let Ok(v) = num.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

#[derive(Clone, Copy, Debug)]
pub struct Discovery {
    pub l3: u32,
    pub r3: u32,
    pub n: u32,
    pub orig_ptr: u32,
    pub counts: [u32; 256],
    pub starts: [u32; 256],
    pub runs_count: usize,
}

impl Discovery {
    #[inline(always)]
    pub fn len3(&self) -> u32 {
        self.r3 - self.l3
    }

    #[inline(always)]
    pub fn orig_inside(&self) -> bool {
        self.orig_ptr >= self.l3 && self.orig_ptr < self.r3
    }

    #[inline(always)]
    pub fn m_anchors(&self) -> u32 {
        if self.orig_inside() {
            self.len3()
        } else {
            self.len3() + 1
        }
    }

    /// Map a row `x in [l3, r3) U {orig_ptr}` to its compact anchor index `0..m_anchors()`.
    #[inline(always)]
    pub fn anchor_of(&self, x: u32) -> u32 {
        if x >= self.l3 && x < self.r3 {
            x - self.l3
        } else {
            debug_assert_eq!(x, self.orig_ptr);
            self.len3()
        }
    }

    #[inline(always)]
    pub fn is_anchor(&self, x: u32) -> bool {
        (x >= self.l3 && x < self.r3) || x == self.orig_ptr
    }

    #[inline(always)]
    pub fn mark_anchor(&self) -> u32 {
        self.anchor_of(self.orig_ptr)
    }
}

#[derive(Clone, Copy)]
struct Seg {
    lo: u32,
    hi: u32,
    dst: u32,
}

#[derive(Clone, Copy)]
struct ChildNode {
    seg: Seg,
    next: u32,
}

#[derive(Clone, Copy)]
struct DfsFrame {
    byte: u8,
    has_byte: bool,
    depth: u32,
    seg_start: u32,
    seg_end: u32,
}

pub struct TrieScratch {
    pub run_pos: Vec<u32>,
    pub run_byte: Vec<u8>,
    two_grams_packed: Vec<Vec<u32>>,
    bnb_touched: Vec<u8>,
    runs: Vec<u64>,
    bucket_run: Vec<u32>,
    seg_pool: Vec<Seg>,
    dfs_frames: Vec<DfsFrame>,
    child_nodes: Vec<ChildNode>,
    hit_nodes: Vec<ChildNode>,
    byte_head: [u32; 256],
    byte_tail: [u32; 256],
    byte_width: [u32; 256],
    byte_touched: Vec<u8>,
    hit_head: [u32; 256],
    hit_tail: [u32; 256],
    hit_width: [u32; 256],
    hit_touched: Vec<u8>,
    word_stack: Vec<u8>,
}

impl Default for TrieScratch {
    fn default() -> Self {
        Self {
            run_pos: Vec::new(),
            run_byte: Vec::new(),
            two_grams_packed: (0..256).map(|_| Vec::new()).collect(),
            bnb_touched: Vec::with_capacity(256),
            runs: Vec::new(),
            bucket_run: Vec::new(),
            seg_pool: Vec::new(),
            dfs_frames: Vec::new(),
            child_nodes: Vec::new(),
            hit_nodes: Vec::new(),
            byte_head: [u32::MAX; 256],
            byte_tail: [u32::MAX; 256],
            byte_width: [0; 256],
            byte_touched: Vec::with_capacity(256),
            hit_head: [u32::MAX; 256],
            hit_tail: [u32::MAX; 256],
            hit_width: [0; 256],
            hit_touched: Vec::with_capacity(256),
            word_stack: Vec::with_capacity(1024),
        }
    }
}

impl TrieScratch {
    pub fn scratch_len_bytes(&self) -> usize {
        let tg: usize = self.two_grams_packed.iter().map(|v| v.len() * 4).sum();
        self.run_pos.len() * 4
            + self.run_byte.len()
            + tg
            + self.runs.len() * 8
            + self.bucket_run.len() * 4
            + self.seg_pool.len() * std::mem::size_of::<Seg>()
            + self.dfs_frames.len() * std::mem::size_of::<DfsFrame>()
            + self.child_nodes.len() * std::mem::size_of::<ChildNode>()
            + self.hit_nodes.len() * std::mem::size_of::<ChildNode>()
            + self.word_stack.len()
    }
}

/// Output of the reuse-gated pruned backward-LF trie on `A_3 = [l3, r3) U {orig_ptr}`.
///
/// For every anchor `u in 0..m_anchors`:
/// - `word_code[u] == u32::MAX` means anchor `u` was pruned (no shortcut -> use Open fallback).
/// - Otherwise `word_code[u]` indexes `spans` (`(len << 32) | start` into `spelling`),
///   and `target_u[u]` is the exact destination anchor in `0..m_anchors`.
#[derive(Default)]
pub struct PrunedShortcuts {
    pub m_anchors: u32,
    pub target_u: Vec<u32>,
    pub word_code: Vec<u32>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub trie_steps: u64,
    pub multi_nodes: u64,
    pub pruned_branches: u64,
    pub pruned_hits: u64,
    pub shortcut_rows: u64,
    pub shortcut_words: u64,
    pub peak_scratch_bytes: usize,
}

impl PrunedShortcuts {
    pub fn clear(&mut self) {
        self.m_anchors = 0;
        self.target_u.clear();
        self.word_code.clear();
        self.spans.clear();
        self.spelling.clear();
        self.trie_steps = 0;
        self.multi_nodes = 0;
        self.pruned_branches = 0;
        self.pruned_hits = 0;
        self.shortcut_rows = 0;
        self.shortcut_words = 0;
        self.peak_scratch_bytes = 0;
    }

    pub fn rep_bytes(&self) -> usize {
        self.target_u.len() * 4
            + self.word_code.len() * 4
            + self.spans.len() * 8
            + self.spelling.len()
    }

    pub fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }

    #[inline(always)]
    pub fn word_slice(&self, code: u32) -> &[u8] {
        let sp = self.spans[code as usize];
        let start = sp as u32 as usize;
        let len = (sp >> 32) as usize;
        &self.spelling[start..start + len]
    }
}

/// Exact O(r) branch-and-bound top-3-gram discovery (bit-identical to #2132/#2262).
/// Returns `Ok(None)` if `enforce_guard` is true and no 3-gram satisfies `len3 * 200 >= n`.
pub fn discover_top_3gram_bnb(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut TrieScratch,
) -> Result<Option<Discovery>, &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    scratch.run_pos.clear();
    scratch.run_byte.clear();
    let mut counts = [0u32; 256];
    let mut total_pos = 0u32;
    maximal(records, |c, pos, width| {
        scratch.run_pos.push(pos);
        scratch.run_byte.push(c);
        counts[usize::from(c)] += width;
        total_pos = pos + width;
    });
    if total_pos as usize != n {
        return Err("records total width != n");
    }
    scratch.run_pos.push(total_pos);
    let runs_count = scratch.run_byte.len();

    let min_req = if enforce_guard {
        (n as u32).div_ceil(200)
    } else {
        1
    };

    let mut starts = [0u32; 256];
    let mut acc = 0u32;
    let mut max_count = 0u32;
    for c in 0..256 {
        starts[c] = acc;
        let cnt = counts[c];
        acc += cnt;
        if cnt > max_count {
            max_count = cnt;
        }
    }
    if enforce_guard && max_count < min_req {
        return Ok(None);
    }

    for v in scratch.two_grams_packed.iter_mut() {
        v.clear();
    }
    scratch.bnb_touched.clear();
    let mut in_bkt = [0u32; 256];
    let mut max_2gram = [0u32; 256];
    let mut global_max_2gram = 0u32;
    let mut j = 0usize;
    let mut y = 0u32;

    for c2 in 0..256 {
        let c2_end = starts[c2] + counts[c2];
        while y < c2_end {
            let r_end = scratch.run_pos[j + 1];
            let step_end = r_end.min(c2_end);
            let ov = step_end - y;
            let c1 = usize::from(scratch.run_byte[j]);
            if in_bkt[c1] == 0 {
                scratch.bnb_touched.push(c1 as u8);
            }
            in_bkt[c1] += ov;
            y = step_end;
            if y == r_end {
                j += 1;
            }
        }
        let c2_tag = (c2 as u32) << 20;
        for &c1b in scratch.bnb_touched.iter() {
            let c1 = usize::from(c1b);
            let len2 = in_bkt[c1];
            in_bkt[c1] = 0;
            scratch.two_grams_packed[c1].push(c2_tag | len2);
            if len2 > max_2gram[c1] {
                max_2gram[c1] = len2;
                if len2 > global_max_2gram {
                    global_max_2gram = len2;
                }
            }
        }
        scratch.bnb_touched.clear();
    }

    if enforce_guard && global_max_2gram < min_req {
        return Ok(None);
    }

    let mut cand_c1 = [0u8; 256];
    let mut ncand = 0usize;
    for (c1, &m2) in max_2gram.iter().enumerate() {
        if m2 >= min_req && m2 > 0 {
            cand_c1[ncand] = c1 as u8;
            ncand += 1;
        }
    }
    cand_c1[..ncand].sort_unstable_by(|&a, &b| {
        max_2gram[usize::from(b)]
            .cmp(&max_2gram[usize::from(a)])
            .then_with(|| a.cmp(&b))
    });

    let mut best_len = min_req;
    let mut best_lo = u32::MAX;
    let mut found_any = false;

    for &c1b in &cand_c1[..ncand] {
        let c1 = usize::from(c1b);
        if found_any && max_2gram[c1] < best_len {
            break;
        }
        let c1_start = starts[c1];
        let mut y_cur = c1_start;
        let tg_len = scratch.two_grams_packed[c1].len();
        for ti in 0..tg_len {
            let len2 = scratch.two_grams_packed[c1][ti] & 0xF_FFFF;
            let end2 = y_cur + len2;
            if len2 >= best_len {
                let mut rj = scratch.run_pos.partition_point(|&p| p <= y_cur) - 1;
                let mut yy = y_cur;
                while yy < end2 {
                    let r_end = scratch.run_pos[rj + 1];
                    let step_end = r_end.min(end2);
                    let ov = step_end - yy;
                    let c0 = usize::from(scratch.run_byte[rj]);
                    if in_bkt[c0] == 0 {
                        scratch.bnb_touched.push(c0 as u8);
                    }
                    in_bkt[c0] += ov;
                    yy = step_end;
                    if yy == r_end {
                        rj += 1;
                    }
                }
                for &c0b in scratch.bnb_touched.iter() {
                    let c0 = usize::from(c0b);
                    let len3 = in_bkt[c0];
                    in_bkt[c0] = 0;
                    if len3 >= best_len {
                        let mut lo3 = starts[c0];
                        for &e in &scratch.two_grams_packed[c0] {
                            let ec = (e >> 20) as usize;
                            if ec >= c1 {
                                break;
                            }
                            lo3 += e & 0xF_FFFF;
                        }
                        if y_cur > c1_start {
                            let mut pj = scratch.run_pos.partition_point(|&p| p <= c1_start) - 1;
                            let mut py = c1_start;
                            while py < y_cur {
                                let r_end = scratch.run_pos[pj + 1];
                                let step_end = r_end.min(y_cur);
                                if scratch.run_byte[pj] == c0b {
                                    lo3 += step_end - py;
                                }
                                py = step_end;
                                if py == r_end {
                                    pj += 1;
                                }
                            }
                        }
                        if !found_any || len3 > best_len || (len3 == best_len && lo3 < best_lo) {
                            best_len = len3;
                            best_lo = lo3;
                            found_any = true;
                        }
                    }
                }
                scratch.bnb_touched.clear();
            }
            y_cur = end2;
        }
    }

    if !found_any || best_len == 0 {
        return Ok(None);
    }
    if enforce_guard && (u64::from(best_len) * 200 < n as u64 || best_len as usize >= n) {
        return Ok(None);
    }

    Ok(Some(Discovery {
        l3: best_lo,
        r3: best_lo + best_len,
        n: n as u32,
        orig_ptr,
        counts,
        starts,
        runs_count,
    }))
}

#[inline(always)]
fn mint_word_rev(
    first_byte: u8,
    word_stack: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let code = spans.len() as u32;
    let start = spelling.len() as u32;
    spelling.push(first_byte);
    for &b in word_stack.iter().rev() {
        spelling.push(b);
    }
    let len = spelling.len() as u32 - start;
    spans.push((u64::from(len) << 32) | u64::from(start));
    code
}

/// Build exact reuse-gated pruned backward-LF shortcuts for `disc` with threshold `tau >= 1`.
///
/// Requires `scratch.run_pos` and `scratch.run_byte` to still hold the block's maximal runs
/// from `discover_top_3gram_bnb`.
/// - For `tau >= 2`: guarantees every emitted shortcut word is used at least `tau` times (`U_1 = 0%`).
/// - For `tau == 1`: builds the complete exact `top_3gram` first-return map.
pub fn build_pruned_top3_trie(
    disc: &Discovery,
    tau: u32,
    scratch: &mut TrieScratch,
    out: &mut PrunedShortcuts,
) {
    assert!(tau >= 1);
    out.clear();
    let n = disc.n as usize;
    let m = disc.m_anchors();
    out.m_anchors = m;
    out.target_u.resize(m as usize, 0);
    out.word_code.resize(m as usize, u32::MAX);

    // Pack maximal L-runs into `runs: Vec<u64>` and coarse `bucket_run: Vec<u32>`.
    // Format: bits 0..20 = r_end, bits 20..40 = (f_start - r_start) & ROW_MASK, bits 40..48 = c.
    let r = scratch.run_byte.len();
    scratch.runs.clear();
    scratch.runs.reserve(r);
    let n_buckets = (n >> BUCKET_SHIFT) + 1;
    scratch.bucket_run.clear();
    scratch.bucket_run.resize(n_buckets, 0);

    let mut f_cur = disc.starts;
    let mut b_idx = 0usize;
    for j in 0..r {
        let r_start = scratch.run_pos[j];
        let r_end = scratch.run_pos[j + 1];
        let c = scratch.run_byte[j];
        let ci = usize::from(c);
        let f_pos = f_cur[ci];
        f_cur[ci] = f_pos + (r_end - r_start);
        let delta = f_pos.wrapping_sub(r_start) & ROW_MASK;
        scratch
            .runs
            .push(u64::from(r_end & ROW_MASK) | (u64::from(delta) << 20) | (u64::from(c) << 40));
        let end_bkt = ((r_end.saturating_sub(1)) as usize) >> BUCKET_SHIFT;
        while b_idx <= end_bkt && b_idx < n_buckets {
            scratch.bucket_run[b_idx] = j as u32;
            b_idx += 1;
        }
    }

    scratch.seg_pool.clear();
    scratch.dfs_frames.clear();
    scratch.word_stack.clear();

    // Seed roots: [l3, r3), plus {orig_ptr} if outside and tau == 1.
    let len3 = disc.len3();
    if !disc.orig_inside() && tau == 1 {
        scratch.seg_pool.push(Seg {
            lo: disc.orig_ptr,
            hi: disc.orig_ptr + 1,
            dst: len3,
        });
        scratch.dfs_frames.push(DfsFrame {
            byte: 0,
            has_byte: false,
            depth: 0,
            seg_start: 0,
            seg_end: 1,
        });
    }
    if len3 >= tau {
        let s0 = scratch.seg_pool.len() as u32;
        scratch.seg_pool.push(Seg {
            lo: disc.l3,
            hi: disc.r3,
            dst: 0,
        });
        scratch.dfs_frames.push(DfsFrame {
            byte: 0,
            has_byte: false,
            depth: 0,
            seg_start: s0,
            seg_end: s0 + 1,
        });
    }

    let l3 = disc.l3;
    let r3 = disc.r3;
    let orig_ptr = disc.orig_ptr;
    let orig_outside = !disc.orig_inside();
    let mut peak_scratch = scratch.scratch_len_bytes();

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn push_list(
        lo: u32,
        hi: u32,
        dst: u32,
        c_idx: usize,
        nodes: &mut Vec<ChildNode>,
        head: &mut [u32; 256],
        tail: &mut [u32; 256],
        width: &mut [u32; 256],
        touched: &mut Vec<u8>,
    ) {
        let idx = nodes.len() as u32;
        nodes.push(ChildNode {
            seg: Seg { lo, hi, dst },
            next: u32::MAX,
        });
        if head[c_idx] == u32::MAX {
            head[c_idx] = idx;
            tail[c_idx] = idx;
            width[c_idx] = hi - lo;
            touched.push(c_idx as u8);
        } else {
            let t = tail[c_idx] as usize;
            nodes[t].next = idx;
            tail[c_idx] = idx;
            width[c_idx] += hi - lo;
        }
    }

    while let Some(frame) = scratch.dfs_frames.pop() {
        out.multi_nodes += 1;
        scratch.word_stack.truncate(frame.depth as usize);
        if frame.has_byte {
            scratch.word_stack.push(frame.byte);
        }

        scratch.child_nodes.clear();
        scratch.byte_touched.clear();
        scratch.hit_nodes.clear();
        scratch.hit_touched.clear();

        let s_start = frame.seg_start as usize;
        let s_end = frame.seg_end as usize;
        let mut j = 0usize;
        let mut cur_y = u32::MAX;

        for si in s_start..s_end {
            let seg = scratch.seg_pool[si];
            let mut a = seg.lo;
            if a != cur_y {
                j = scratch.bucket_run[(a >> BUCKET_SHIFT) as usize] as usize;
                while (scratch.runs[j] & u64::from(ROW_MASK)) as u32 <= a {
                    j += 1;
                }
            }
            while a < seg.hi {
                let run = scratch.runs[j];
                let r_end = (run & u64::from(ROW_MASK)) as u32;
                let b = seg.hi.min(r_end);
                let delta = ((run >> 20) & u64::from(ROW_MASK)) as u32;
                let c = (run >> 40) as u8;
                let ci = usize::from(c);
                let x0 = a.wrapping_add(delta) & ROW_MASK;
                let w = b - a;
                let x1 = x0 + w;
                let new_dst = seg.dst + (a - seg.lo);
                out.trie_steps += 1;

                // Split [x0, x1) against anchor set A_3 = [l3, r3) U {orig_ptr}.
                // First handle [l3, r3) overlap, then optional outside orig_ptr.
                let push_non_l3 = |lo: u32, hi: u32, dst0: u32, scratch: &mut TrieScratch| {
                    if orig_outside && lo <= orig_ptr && orig_ptr < hi {
                        let od = dst0 + (orig_ptr - lo);
                        push_list(
                            orig_ptr,
                            orig_ptr + 1,
                            od,
                            ci,
                            &mut scratch.hit_nodes,
                            &mut scratch.hit_head,
                            &mut scratch.hit_tail,
                            &mut scratch.hit_width,
                            &mut scratch.hit_touched,
                        );
                        if lo < orig_ptr {
                            push_list(
                                lo,
                                orig_ptr,
                                dst0,
                                ci,
                                &mut scratch.child_nodes,
                                &mut scratch.byte_head,
                                &mut scratch.byte_tail,
                                &mut scratch.byte_width,
                                &mut scratch.byte_touched,
                            );
                        }
                        if orig_ptr + 1 < hi {
                            push_list(
                                orig_ptr + 1,
                                hi,
                                dst0 + (orig_ptr + 1 - lo),
                                ci,
                                &mut scratch.child_nodes,
                                &mut scratch.byte_head,
                                &mut scratch.byte_tail,
                                &mut scratch.byte_width,
                                &mut scratch.byte_touched,
                            );
                        }
                    } else {
                        push_list(
                            lo,
                            hi,
                            dst0,
                            ci,
                            &mut scratch.child_nodes,
                            &mut scratch.byte_head,
                            &mut scratch.byte_tail,
                            &mut scratch.byte_width,
                            &mut scratch.byte_touched,
                        );
                    }
                };

                if x1 <= l3 || x0 >= r3 {
                    push_non_l3(x0, x1, new_dst, scratch);
                } else {
                    if x0 < l3 {
                        push_non_l3(x0, l3, new_dst, scratch);
                    }
                    let h_lo = x0.max(l3);
                    let h_hi = x1.min(r3);
                    push_list(
                        h_lo,
                        h_hi,
                        new_dst + (h_lo - x0),
                        ci,
                        &mut scratch.hit_nodes,
                        &mut scratch.hit_head,
                        &mut scratch.hit_tail,
                        &mut scratch.hit_width,
                        &mut scratch.hit_touched,
                    );
                    if x1 > r3 {
                        push_non_l3(r3, x1, new_dst + (r3 - x0), scratch);
                    }
                }

                a = b;
                if a == r_end {
                    j += 1;
                }
            }
            cur_y = a;
        }

        // Reclaim parent's seg_pool slice before appending children!
        scratch.seg_pool.truncate(s_start);

        // Emit hits meeting reuse threshold `tau`.
        for &cb in &scratch.hit_touched {
            let ci = usize::from(cb);
            let hw = scratch.hit_width[ci];
            let mut idx = scratch.hit_head[ci];
            scratch.hit_head[ci] = u32::MAX;
            scratch.hit_tail[ci] = u32::MAX;
            scratch.hit_width[ci] = 0;

            if hw < tau {
                out.pruned_hits += u64::from(hw);
                continue;
            }
            let code = mint_word_rev(cb, &scratch.word_stack, &mut out.spans, &mut out.spelling);
            out.shortcut_words += 1;
            while idx != u32::MAX {
                let node = scratch.hit_nodes[idx as usize];
                let s = node.seg;
                let w = s.hi - s.lo;
                out.shortcut_rows += u64::from(w);
                if s.lo >= l3 && s.hi <= r3 {
                    let u0 = (s.lo - l3) as usize;
                    for d in 0..w as usize {
                        out.target_u[u0 + d] = s.dst + d as u32;
                        out.word_code[u0 + d] = code;
                    }
                } else {
                    debug_assert_eq!(s.lo, orig_ptr);
                    debug_assert_eq!(w, 1);
                    let u0 = len3 as usize;
                    out.target_u[u0] = s.dst;
                    out.word_code[u0] = code;
                }
                idx = node.next;
            }
        }

        // Push non-anchor child branches meeting reuse threshold `tau`.
        let next_depth = scratch.word_stack.len() as u32;
        for &cb in &scratch.byte_touched {
            let ci = usize::from(cb);
            let bw = scratch.byte_width[ci];
            let mut idx = scratch.byte_head[ci];
            scratch.byte_head[ci] = u32::MAX;
            scratch.byte_tail[ci] = u32::MAX;
            scratch.byte_width[ci] = 0;

            if bw < tau {
                out.pruned_branches += u64::from(bw);
                continue;
            }
            let child_start = scratch.seg_pool.len() as u32;
            while idx != u32::MAX {
                let node = scratch.child_nodes[idx as usize];
                scratch.seg_pool.push(node.seg);
                idx = node.next;
            }
            let child_end = scratch.seg_pool.len() as u32;
            scratch.dfs_frames.push(DfsFrame {
                byte: cb,
                has_byte: true,
                depth: next_depth,
                seg_start: child_start,
                seg_end: child_end,
            });
        }

        let cur_bytes = scratch.scratch_len_bytes();
        if cur_bytes > peak_scratch {
            peak_scratch = cur_bytes;
        }
    }

    out.peak_scratch_bytes = peak_scratch;
}

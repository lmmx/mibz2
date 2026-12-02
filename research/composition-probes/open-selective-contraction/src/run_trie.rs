#![forbid(unsafe_code)]
//! Run-native affine-interval tau-pruned backward-LF first-return trie + branch-and-bound
//! top-3-gram discovery, patched directly into `OpenCore` on `V = Ret_A` (Theorem 1 & 1B).

use crate::open_core::{maximal, starts, OpenCore, INLINE};
use std::time::Instant;

pub const MAX_BLOCK_N: usize = 900_000;
const PAGE_SHIFT: u32 = 7; // 128 rows per directory page (~7k u32s = 28 KiB/blk)

#[derive(Clone, Copy, Debug)]
pub struct DestSeg {
    pub src_off: u32,
    pub dst_u: u32,
    pub len: u32,
}

#[derive(Clone, Copy, Debug)]
struct TrieNode {
    cur_lo: u32,
    cur_hi: u32,
    seg_start: u32,
    seg_end: u32,
    parent: u32,
    byte: u8,
    depth: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HybridBuildStats {
    pub a_lo: u32,
    pub a_hi: u32,
    pub m_open: u32,
    pub open_words: u32,
    pub shortcut_words: u32,
    pub shortcut_rows: u32,
    pub u1_bytes: usize,
    pub shortcut_spelling_bytes: usize,
    pub trie_steps: u64,
    pub expanded_nodes: u64,
    pub single_run_fast: u64,
    pub code_cap_hits: u32,
    pub declined: bool,
    pub disc_ns: u64,
    pub open_a6a_ns: u64,
    pub open_a6b_ns: u64,
    pub open_a6c_ns: u64,
    pub trie_ns: u64,
}

pub struct RunTrieScratch {
    pub run_pos: Vec<u32>,
    pub run_lf: Vec<u32>,
    pub run_byte: Vec<u8>,
    pub page_dir: Vec<u32>,
    two_grams_packed: Vec<Vec<u32>>,
    bnb_touched: Vec<u8>,
    // Reusable DFS buffers
    nodes: Vec<TrieNode>,
    stack: Vec<u32>,
    segs: Vec<DestSeg>,
    sym_cnt: [u32; 256],
    sym_first_lf: [u32; 256],
    sym_touched: Vec<u8>,
    sym_segs: Vec<Vec<DestSeg>>,
    sym_off: [u32; 256],
    word_buf: Vec<u8>,
}

impl Default for RunTrieScratch {
    fn default() -> Self {
        Self {
            run_pos: Vec::new(),
            run_lf: Vec::new(),
            run_byte: Vec::new(),
            page_dir: Vec::new(),
            two_grams_packed: (0..256).map(|_| Vec::new()).collect(),
            bnb_touched: Vec::with_capacity(256),
            nodes: Vec::new(),
            stack: Vec::new(),
            segs: Vec::new(),
            sym_cnt: [0; 256],
            sym_first_lf: [0; 256],
            sym_touched: Vec::with_capacity(256),
            sym_segs: (0..256).map(|_| Vec::new()).collect(),
            sym_off: [0; 256],
            word_buf: Vec::with_capacity(256),
        }
    }
}

impl RunTrieScratch {
    /// Current length-based scratch footprint in bytes (honest memory accounting).
    pub fn scratch_len_bytes(&self) -> usize {
        self.run_pos.len() * 4
            + self.run_lf.len() * 4
            + self.run_byte.len()
            + self.page_dir.len() * 4
            + self.nodes.len() * std::mem::size_of::<TrieNode>()
            + self.stack.len() * 4
            + self.segs.len() * std::mem::size_of::<DestSeg>()
            + self
                .two_grams_packed
                .iter()
                .map(|v| v.len() * 4)
                .sum::<usize>()
            + self
                .sym_segs
                .iter()
                .map(|v| v.len() * std::mem::size_of::<DestSeg>())
                .sum::<usize>()
    }

    /// Current allocated capacity footprint in bytes.
    pub fn scratch_cap_bytes(&self) -> usize {
        self.run_pos.capacity() * 4
            + self.run_lf.capacity() * 4
            + self.run_byte.capacity()
            + self.page_dir.capacity() * 4
            + self.nodes.capacity() * std::mem::size_of::<TrieNode>()
            + self.stack.capacity() * 4
            + self.segs.capacity() * std::mem::size_of::<DestSeg>()
            + self
                .two_grams_packed
                .iter()
                .map(|v| v.capacity() * 4)
                .sum::<usize>()
            + self
                .sym_segs
                .iter()
                .map(|v| v.capacity() * std::mem::size_of::<DestSeg>())
                .sum::<usize>()
    }

    #[inline(always)]
    fn find_run(&self, row: u32) -> usize {
        let mut r = self.page_dir[(row >> PAGE_SHIFT) as usize] as usize;
        while self.run_pos[r + 1] <= row {
            r += 1;
        }
        r
    }

    /// Build `page_dir` from `run_pos` in one linear scan (`O(r + n/128)`).
    fn build_page_dir(&mut self, n: u32) {
        let pages = ((n as usize) >> PAGE_SHIFT) + 2;
        self.page_dir.clear();
        self.page_dir.resize(pages, 0);
        let r = self.run_byte.len();
        if r == 0 {
            return;
        }
        let mut cur_r = 0usize;
        for pg in 0..pages {
            let row = (pg as u32) << PAGE_SHIFT;
            while cur_r + 1 < r && self.run_pos[cur_r + 1] <= row {
                cur_r += 1;
            }
            self.page_dir[pg] = cur_r as u32;
        }
    }
}

/// Branch-and-bound top-3-gram discovery directly from `records`, populating `run_pos`,
/// `run_lf`, `run_byte`, and `page_dir` in the same scratch with zero `4n` `LF` array.
///
/// Returns `Ok(None)` when `enforce_guard == true` and no 3-gram satisfies `len3 * 200 >= n`
/// (or `len3 < min_a`).
pub fn discover_top_3gram_and_index(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    min_a: u32,
    scratch: &mut RunTrieScratch,
) -> Result<Option<(u32, u32)>, &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    scratch.run_pos.clear();
    scratch.run_lf.clear();
    scratch.run_byte.clear();
    let mut counts = [0u32; 256];
    let mut total_pos = 0u32;
    maximal(records, |c, pos, width| {
        let ci = usize::from(c);
        scratch.run_pos.push(pos);
        scratch.run_lf.push(counts[ci]);
        scratch.run_byte.push(c);
        counts[ci] += width;
        total_pos = pos + width;
    });
    if total_pos as usize != n {
        return Err("records total width != n");
    }
    scratch.run_pos.push(total_pos);

    let min_req = if enforce_guard {
        (n as u32).div_ceil(200).max(min_a)
    } else {
        min_a.max(1)
    };

    let st = starts(counts);
    let mut max_count = 0u32;
    for &cnt in &counts {
        if cnt > max_count {
            max_count = cnt;
        }
    }
    if enforce_guard && max_count < min_req {
        return Ok(None);
    }

    // Pass 1b: collect packed 2-gram entries `(c2 << 20) | len2` per c1, plus `max_2gram[c1]`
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
        let c2_end = st[c2] + counts[c2];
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
        for &c1b in &scratch.bnb_touched {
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

    // Pass 1c: Branch-and-bound over c1 sorted by descending max_2gram[c1]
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
        let c1_start = st[c1];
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
                for &c0b in &scratch.bnb_touched {
                    let c0 = usize::from(c0b);
                    let len3 = in_bkt[c0];
                    in_bkt[c0] = 0;
                    if len3 >= best_len {
                        let mut lo3 = st[c0];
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

    if !found_any {
        return Ok(None);
    }

    // Finalize run_lf with bucket starts and build O(1) page_dir only once accepted!
    for (lf, &b) in scratch.run_lf.iter_mut().zip(scratch.run_byte.iter()) {
        *lf += st[usize::from(b)];
    }
    scratch.build_page_dir(n as u32);

    Ok(Some((best_lo, best_lo + best_len)))
}

/// Helper: push `(src_off, dst_u, len)` onto `vec`, coalescing adjacent slope-+1 segments.
#[inline(always)]
fn push_seg_coalesced(vec: &mut Vec<DestSeg>, src_off: u32, dst_u: u32, len: u32) {
    if len == 0 {
        return;
    }
    if let Some(last) = vec.last_mut() {
        if last.src_off + last.len == src_off && last.dst_u + last.len == dst_u {
            last.len += len;
            return;
        }
    }
    vec.push(DestSeg {
        src_off,
        dst_u,
        len,
    });
}

/// Slice a parent segment range `segs[seg_start..seg_end]` to sub-offset `[sub_lo, sub_hi)`
/// (rebased to `src_off = 0`), appending into `segs` and returning `(new_start, new_end)`.
fn slice_segs(
    segs: &mut Vec<DestSeg>,
    seg_start: u32,
    seg_end: u32,
    sub_lo: u32,
    sub_hi: u32,
) -> (u32, u32) {
    let out_start = segs.len() as u32;
    let mut i = seg_start as usize;
    let end = seg_end as usize;
    while i < end {
        let s = segs[i];
        let s_hi = s.src_off + s.len;
        if s_hi <= sub_lo {
            i += 1;
            continue;
        }
        if s.src_off >= sub_hi {
            break;
        }
        let ov_lo = s.src_off.max(sub_lo);
        let ov_hi = s_hi.min(sub_hi);
        let ov_len = ov_hi - ov_lo;
        let new_dst = s.dst_u + (ov_lo - s.src_off);
        let new_off = ov_lo - sub_lo;
        segs.push(DestSeg {
            src_off: new_off,
            dst_u: new_dst,
            len: ov_len,
        });
        i += 1;
    }
    (out_start, segs.len() as u32)
}

/// Run-native affine-interval tau-pruned backward-LF first-return trie (Theorem 2 + Theorem 1).
///
/// Patches accepted shortcuts `(u -> (dst_u, code))` directly in-place into `core.edges`
/// at `a_open_lo + u`, adding each shortcut's forward word to `core`'s dictionary.
/// Preserves bit-31 anchor headroom when `!wide` (any shortcut that would overflow `31 - bits`
/// leaves its rows on their exact `OpenCells` edges, preserving Theorem 1 exactness).
#[allow(clippy::too_many_arguments)]
pub fn patch_open_with_run_trie(
    core: &mut OpenCore,
    bits: u32,
    wide: bool,
    a_lo: u32,
    a_hi: u32,
    a_open_lo: u32,
    tau: u32,
    max_depth: u32,
    scratch: &mut RunTrieScratch,
    stats: &mut HybridBuildStats,
) {
    let m_a = a_hi - a_lo;
    if m_a == 0 || m_a < tau {
        return;
    }

    // Reserve bit 31 for 4-lane anchor tag when !wide.
    let max_code: u32 = if wide {
        u32::MAX - 1
    } else {
        (1u32 << (31 - bits)) - 1
    };

    scratch.nodes.clear();
    scratch.stack.clear();
    scratch.segs.clear();

    scratch.segs.push(DestSeg {
        src_off: 0,
        dst_u: 0,
        len: m_a,
    });
    scratch.nodes.push(TrieNode {
        cur_lo: a_lo,
        cur_hi: a_hi,
        seg_start: 0,
        seg_end: 1,
        parent: u32::MAX,
        byte: 0,
        depth: 0,
    });
    scratch.stack.push(0);

    // Reusable child staging to avoid borrowing `scratch.segs` mutably while iterating.
    let mut children_stage: Vec<(u8, u32, u32, u32, u32)> = Vec::with_capacity(64);

    while let Some(node_idx) = scratch.stack.pop() {
        let node = scratch.nodes[node_idx as usize];
        let w = node.cur_hi - node.cur_lo;
        if w < tau || node.depth >= max_depth {
            continue;
        }
        stats.expanded_nodes += 1;

        let r0 = scratch.find_run(node.cur_lo);
        let r0_end = scratch.run_pos[r0 + 1];

        // FAST PATH: entire [cur_lo, cur_hi) sits inside ONE single L-run -> O(1), ZERO seg copy!
        if r0_end >= node.cur_hi {
            stats.single_run_fast += 1;
            stats.trie_steps += 1;
            let c = scratch.run_byte[r0];
            let child_lo = scratch.run_lf[r0] + (node.cur_lo - scratch.run_pos[r0]);
            let child_hi = child_lo + w;
            let next_depth = node.depth + 1;

            let in_lo = child_lo.max(a_lo);
            let in_hi = child_hi.min(a_hi);
            if in_lo < in_hi {
                let in_cnt = in_hi - in_lo;
                let keep = in_cnt >= tau && (tau == 1 || next_depth >= 2);
                if keep {
                    if (core.lens.len() as u32) <= max_code {
                        // Materialize forward word once by walking parent chain.
                        scratch.word_buf.clear();
                        scratch.word_buf.push(c);
                        let mut cur = node_idx;
                        while scratch.nodes[cur as usize].parent != u32::MAX {
                            let nd = scratch.nodes[cur as usize];
                            scratch.word_buf.push(nd.byte);
                            cur = nd.parent;
                        }
                        // Note: `word_buf` is ALREADY in forward order!
                        // Wait: node pushed `c` at the FRONT (leftmost byte, since backward-LF prepends `c`)!
                        // Walk: root -> b1 (last byte) -> b2 -> ... -> c (first byte).
                        // Pushing `c` first, then `node.byte`, ..., down to `b1` yields `[c, ..., b1]` = exact FORWARD order!
                        let code = core.push_word(&scratch.word_buf);
                        stats.shortcut_words += 1;
                        stats.shortcut_spelling_bytes += scratch.word_buf.len();
                        if in_cnt == 1 {
                            stats.u1_bytes += scratch.word_buf.len();
                        }
                        let sub_lo = in_lo - child_lo;
                        let sub_hi = in_hi - child_lo;
                        let pack = if wide { 0 } else { code << bits };
                        let mut si = node.seg_start as usize;
                        let se = node.seg_end as usize;
                        while si < se {
                            let seg = scratch.segs[si];
                            let s_hi = seg.src_off + seg.len;
                            if s_hi <= sub_lo {
                                si += 1;
                                continue;
                            }
                            if seg.src_off >= sub_hi {
                                break;
                            }
                            let ov_lo = seg.src_off.max(sub_lo);
                            let ov_hi = s_hi.min(sub_hi);
                            let src_base = (a_open_lo + (child_lo + ov_lo - a_lo)) as usize;
                            let dst_base = a_open_lo + seg.dst_u + (ov_lo - seg.src_off);
                            let count = (ov_hi - ov_lo) as usize;
                            stats.shortcut_rows += count as u32;
                            if wide {
                                for k in 0..count {
                                    core.edges[src_base + k] = dst_base + k as u32;
                                    core.extra[src_base + k] = code;
                                }
                            } else {
                                for k in 0..count {
                                    core.edges[src_base + k] = pack | (dst_base + k as u32);
                                }
                            }
                            si += 1;
                        }
                    } else {
                        stats.code_cap_hits += 1;
                    }
                }
                // Outside left piece [child_lo, in_lo)
                if in_lo > child_lo {
                    let l_cnt = in_lo - child_lo;
                    if l_cnt >= tau {
                        let (ns, ne) =
                            slice_segs(&mut scratch.segs, node.seg_start, node.seg_end, 0, l_cnt);
                        let new_id = scratch.nodes.len() as u32;
                        scratch.nodes.push(TrieNode {
                            cur_lo: child_lo,
                            cur_hi: in_lo,
                            seg_start: ns,
                            seg_end: ne,
                            parent: node_idx,
                            byte: c,
                            depth: next_depth,
                        });
                        scratch.stack.push(new_id);
                    }
                }
                // Outside right piece [in_hi, child_hi)
                if child_hi > in_hi {
                    let r_cnt = child_hi - in_hi;
                    if r_cnt >= tau {
                        let r_off = in_hi - child_lo;
                        let (ns, ne) =
                            slice_segs(&mut scratch.segs, node.seg_start, node.seg_end, r_off, w);
                        let new_id = scratch.nodes.len() as u32;
                        scratch.nodes.push(TrieNode {
                            cur_lo: in_hi,
                            cur_hi: child_hi,
                            seg_start: ns,
                            seg_end: ne,
                            parent: node_idx,
                            byte: c,
                            depth: next_depth,
                        });
                        scratch.stack.push(new_id);
                    }
                }
            } else {
                // Entire child lies outside A: ZERO segment copy! Reuse `(seg_start, seg_end)`!
                let new_id = scratch.nodes.len() as u32;
                scratch.nodes.push(TrieNode {
                    cur_lo: child_lo,
                    cur_hi: child_hi,
                    seg_start: node.seg_start,
                    seg_end: node.seg_end,
                    parent: node_idx,
                    byte: c,
                    depth: next_depth,
                });
                scratch.stack.push(new_id);
            }
            continue;
        }

        // GENERAL PATH: [cur_lo, cur_hi) spans >= 2 L-runs.
        // Pass 1 over overlapping runs: count per byte & record first LF start.
        scratch.sym_touched.clear();
        let mut r = r0;
        let mut y = node.cur_lo;
        while y < node.cur_hi {
            let r_end = scratch.run_pos[r + 1];
            let step_end = r_end.min(node.cur_hi);
            let ov = step_end - y;
            let ci = usize::from(scratch.run_byte[r]);
            if scratch.sym_cnt[ci] == 0 {
                scratch.sym_first_lf[ci] = scratch.run_lf[r] + (y - scratch.run_pos[r]);
                scratch.sym_touched.push(ci as u8);
            }
            scratch.sym_cnt[ci] += ov;
            y = step_end;
            if y == r_end {
                r += 1;
            }
        }

        // Check if any symbol survives pruning (`cnt >= tau`).
        let mut any_survivor = false;
        for &cb in &scratch.sym_touched {
            let ci = usize::from(cb);
            if scratch.sym_cnt[ci] >= tau {
                scratch.sym_segs[ci].clear();
                scratch.sym_off[ci] = 0;
                any_survivor = true;
            }
        }
        if !any_survivor {
            for &cb in &scratch.sym_touched {
                scratch.sym_cnt[usize::from(cb)] = 0;
            }
            continue;
        }

        // Pass 2 over overlapping runs: distribute parent DestSegs ONLY to surviving symbols.
        let mut r = r0;
        let mut y = node.cur_lo;
        let mut si = node.seg_start as usize;
        let se = node.seg_end as usize;
        while y < node.cur_hi {
            let r_end = scratch.run_pos[r + 1];
            let step_end = r_end.min(node.cur_hi);
            let ci = usize::from(scratch.run_byte[r]);
            if scratch.sym_cnt[ci] >= tau {
                let mut rel_y = y - node.cur_lo;
                let rel_end = step_end - node.cur_lo;
                while si < se && scratch.segs[si].src_off + scratch.segs[si].len <= rel_y {
                    si += 1;
                }
                let mut cur_si = si;
                while rel_y < rel_end && cur_si < se {
                    let seg = scratch.segs[cur_si];
                    let s_hi = seg.src_off + seg.len;
                    let ov_hi = s_hi.min(rel_end);
                    let ov_len = ov_hi - rel_y;
                    let dst_u = seg.dst_u + (rel_y - seg.src_off);
                    let dst_off = scratch.sym_off[ci];
                    push_seg_coalesced(&mut scratch.sym_segs[ci], dst_off, dst_u, ov_len);
                    scratch.sym_off[ci] = dst_off + ov_len;
                    rel_y = ov_hi;
                    if rel_y == s_hi {
                        cur_si += 1;
                    }
                }
                si = cur_si;
            }
            y = step_end;
            if y == r_end {
                r += 1;
            }
        }

        // Flush surviving children into `scratch.segs` and clear `sym_cnt`.
        children_stage.clear();
        for &cb in &scratch.sym_touched {
            let ci = usize::from(cb);
            let cnt = scratch.sym_cnt[ci];
            let child_lo = scratch.sym_first_lf[ci];
            scratch.sym_cnt[ci] = 0;
            if cnt >= tau {
                let s0 = scratch.segs.len() as u32;
                scratch.segs.extend_from_slice(&scratch.sym_segs[ci]);
                let s1 = scratch.segs.len() as u32;
                children_stage.push((cb, child_lo, child_lo + cnt, s0, s1));
            }
        }

        let next_depth = node.depth + 1;
        for &(c, child_lo, child_hi, seg_s, seg_e) in &children_stage {
            stats.trie_steps += 1;
            let cw = child_hi - child_lo;
            let in_lo = child_lo.max(a_lo);
            let in_hi = child_hi.min(a_hi);
            if in_lo < in_hi {
                let in_cnt = in_hi - in_lo;
                let keep = in_cnt >= tau && (tau == 1 || next_depth >= 2);
                if keep {
                    if (core.lens.len() as u32) <= max_code {
                        scratch.word_buf.clear();
                        scratch.word_buf.push(c);
                        let mut cur = node_idx;
                        while scratch.nodes[cur as usize].parent != u32::MAX {
                            let nd = scratch.nodes[cur as usize];
                            scratch.word_buf.push(nd.byte);
                            cur = nd.parent;
                        }
                        let code = core.push_word(&scratch.word_buf);
                        stats.shortcut_words += 1;
                        stats.shortcut_spelling_bytes += scratch.word_buf.len();
                        if in_cnt == 1 {
                            stats.u1_bytes += scratch.word_buf.len();
                        }
                        let sub_lo = in_lo - child_lo;
                        let sub_hi = in_hi - child_lo;
                        let pack = if wide { 0 } else { code << bits };
                        let mut si = seg_s as usize;
                        let se = seg_e as usize;
                        while si < se {
                            let seg = scratch.segs[si];
                            let s_hi = seg.src_off + seg.len;
                            if s_hi <= sub_lo {
                                si += 1;
                                continue;
                            }
                            if seg.src_off >= sub_hi {
                                break;
                            }
                            let ov_lo = seg.src_off.max(sub_lo);
                            let ov_hi = s_hi.min(sub_hi);
                            let src_base = (a_open_lo + (child_lo + ov_lo - a_lo)) as usize;
                            let dst_base = a_open_lo + seg.dst_u + (ov_lo - seg.src_off);
                            let count = (ov_hi - ov_lo) as usize;
                            stats.shortcut_rows += count as u32;
                            if wide {
                                for k in 0..count {
                                    core.edges[src_base + k] = dst_base + k as u32;
                                    core.extra[src_base + k] = code;
                                }
                            } else {
                                for k in 0..count {
                                    core.edges[src_base + k] = pack | (dst_base + k as u32);
                                }
                            }
                            si += 1;
                        }
                    } else {
                        stats.code_cap_hits += 1;
                    }
                }
                if in_lo > child_lo {
                    let l_cnt = in_lo - child_lo;
                    if l_cnt >= tau {
                        let (ns, ne) = slice_segs(&mut scratch.segs, seg_s, seg_e, 0, l_cnt);
                        let new_id = scratch.nodes.len() as u32;
                        scratch.nodes.push(TrieNode {
                            cur_lo: child_lo,
                            cur_hi: in_lo,
                            seg_start: ns,
                            seg_end: ne,
                            parent: node_idx,
                            byte: c,
                            depth: next_depth,
                        });
                        scratch.stack.push(new_id);
                    }
                }
                if child_hi > in_hi {
                    let r_cnt = child_hi - in_hi;
                    if r_cnt >= tau {
                        let r_off = in_hi - child_lo;
                        let (ns, ne) = slice_segs(&mut scratch.segs, seg_s, seg_e, r_off, cw);
                        let new_id = scratch.nodes.len() as u32;
                        scratch.nodes.push(TrieNode {
                            cur_lo: in_hi,
                            cur_hi: child_hi,
                            seg_start: ns,
                            seg_end: ne,
                            parent: node_idx,
                            byte: c,
                            depth: next_depth,
                        });
                        scratch.stack.push(new_id);
                    }
                }
            } else {
                let new_id = scratch.nodes.len() as u32;
                scratch.nodes.push(TrieNode {
                    cur_lo: child_lo,
                    cur_hi: child_hi,
                    seg_start: seg_s,
                    seg_end: seg_e,
                    parent: node_idx,
                    byte: c,
                    depth: next_depth,
                });
                scratch.stack.push(new_id);
            }
        }
    }
}

/// Full paid online construction of `HybridOpenTop3` from `records`:
///   1. Branch-and-bound top-3-gram discovery + run index (declines cleanly to standard OpenCells
///      on guard blocks where no 3-gram meets density/size bar).
///   2. `OpenCore` on `V = Ret_A` (`A6a + A6b + A6c`).
///   3. Run-native affine-interval tau-pruned backward trie patching `core.edges[a_open_lo..]`.
///
/// Returns `(mark, bits, wide, a_open_lo, m_a, shortcut_code_start, stats)`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn construct_hybrid_open_top3(
    core: &mut OpenCore,
    scratch: &mut RunTrieScratch,
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    open_limit: u32,
    tau: u32,
    max_depth: u32,
    enforce_guard: bool,
    out: &mut Vec<u8>,
) -> Result<(u32, u32, bool, u32, u32, u32, HybridBuildStats), &'static str> {
    let mut stats = HybridBuildStats::default();
    let t_disc0 = Instant::now();
    let disc =
        discover_top_3gram_and_index(records, n, orig_ptr, enforce_guard, tau.max(16), scratch)?;
    stats.disc_ns = t_disc0.elapsed().as_nanos() as u64;

    let Some((a_lo, a_hi)) = disc else {
        // Declined: build pure OpenCells cleanly!
        stats.declined = true;
        let (a6a_ns, a6b_ns, f, heads, cursors) =
            core.run_a6a_a6b_outq(records, n as u32, orig_ptr, open_limit, out);
        let t_c0 = Instant::now();
        let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
        stats.open_a6a_ns = a6a_ns;
        stats.open_a6b_ns = a6b_ns;
        stats.open_a6c_ns = t_c0.elapsed().as_nanos() as u64;
        stats.m_open = f.m;
        stats.open_words = core.lens.len() as u32;
        return Ok((f.mark, bits, wide, 0, 0, u32::MAX, stats));
    };

    stats.a_lo = a_lo;
    stats.a_hi = a_hi;
    let m_a = a_hi - a_lo;

    let (a6a_ns, a6b_ns, f, heads, cursors, a_open_lo) = core.run_a6a_a6b_with_anchor(
        records, n as u32, orig_ptr, open_limit, a_lo, a_hi, out, None,
    );
    let t_c0 = Instant::now();
    let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
    let a6c_ns = t_c0.elapsed().as_nanos() as u64;

    stats.open_a6a_ns = a6a_ns;
    stats.open_a6b_ns = a6b_ns;
    stats.open_a6c_ns = a6c_ns;
    stats.m_open = f.m;
    let shortcut_code_start = core.lens.len() as u32;
    stats.open_words = shortcut_code_start;

    let t_trie0 = Instant::now();
    patch_open_with_run_trie(
        core, bits, wide, a_lo, a_hi, a_open_lo, tau, max_depth, scratch, &mut stats,
    );
    stats.trie_ns = t_trie0.elapsed().as_nanos() as u64;

    // Ensure `out` is sized cleanly for caller.
    let _ = INLINE;
    Ok((
        f.mark,
        bits,
        wide,
        a_open_lo,
        m_a,
        shortcut_code_start,
        stats,
    ))
}

/// Helper: encode a raw `L` column into bzip2-style capped-127 run `records: Vec<u16>`.
pub fn encode_l_to_records(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut run = 1usize;
        while i + run < l.len() && l[i + run] == c {
            run += 1;
        }
        let mut left = run;
        while left > 0 {
            let chunk = left.min(127);
            recs.push((u16::from(c) << 8) | (chunk as u16));
            left -= chunk;
        }
        i += run;
    }
    recs
}

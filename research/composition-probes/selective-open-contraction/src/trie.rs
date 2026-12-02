//! Exact branch-and-bound top-3-gram discovery and reuse-gated pruned backward-LF trie
//! overlaying shortcuts directly onto `OpenRKernel` (`U_1 = 0%`, zero fallback branch).

#![forbid(unsafe_code)]

use crate::open_base::{long_slot, maximal, thread_cpu_ns, OpenRKernel, OpenRMeta, INLINE, LONG};

pub const MAX_BLOCK_N: usize = 900_000;
const ROW_MASK: u32 = (1 << 20) - 1;
const BUCKET_SHIFT: u32 = 5;

#[derive(Clone, Copy, Debug)]
pub struct Discovery {
    pub l3: u32,
    pub r3: u32,
    pub starts: [u32; 256],
    pub counts: [u32; 256],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TrieStats {
    pub trie_nodes: u64,
    pub fast_single_steps: u64,
    pub leaf_intervals: u64,
    pub shortcut_rows: u64,
    pub shortcut_words: u64,
    pub shortcut_bytes_dict: u64,
    pub pruned_branches: u64,
    pub table_ns: u64,
    pub trie_ns: u64,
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
    word_stack: Vec<u8>,
    seg_pool: Vec<Seg>,
    dfs_frames: Vec<DfsFrame>,
    child_nodes: Vec<ChildNode>,
    byte_head: [u32; 256],
    byte_tail: [u32; 256],
    byte_width: [u32; 256],
    byte_touched: Vec<u8>,
    /// Reusable buffer for landing pieces of a byte `c` inside `[l3, r3)`
    leaf_pieces: Vec<(u32, u32, u32)>,
    word_buf: Vec<u8>,
}

impl Default for TrieScratch {
    fn default() -> Self {
        Self {
            run_pos: Vec::new(),
            run_byte: Vec::new(),
            two_grams_packed: (0..256).map(|_| Vec::new()).collect(),
            bnb_touched: Vec::new(),
            runs: Vec::new(),
            bucket_run: Vec::new(),
            word_stack: Vec::new(),
            seg_pool: Vec::new(),
            dfs_frames: Vec::new(),
            child_nodes: Vec::new(),
            byte_head: [u32::MAX; 256],
            byte_tail: [u32::MAX; 256],
            byte_width: [0; 256],
            byte_touched: Vec::new(),
            leaf_pieces: Vec::new(),
            word_buf: Vec::new(),
        }
    }
}

impl TrieScratch {
    pub fn scratch_bytes(&self) -> usize {
        let tg: usize = self.two_grams_packed.iter().map(|v| v.capacity() * 4).sum();
        self.run_pos.capacity() * 4
            + self.run_byte.capacity()
            + tg
            + self.bnb_touched.capacity()
            + self.runs.capacity() * 8
            + self.bucket_run.capacity() * 4
            + self.word_stack.capacity()
            + self.seg_pool.capacity() * std::mem::size_of::<Seg>()
            + self.dfs_frames.capacity() * std::mem::size_of::<DfsFrame>()
            + self.child_nodes.capacity() * std::mem::size_of::<ChildNode>()
            + self.byte_touched.capacity()
            + self.leaf_pieces.capacity() * 12
            + self.word_buf.capacity()
    }
}

/// Exact O(r) branch-and-bound top-3-gram discovery from bzip2 run records.
/// Populates `scratch.run_pos` and `scratch.run_byte` in the same pass.
/// Returns `Ok(None)` when `enforce_guard == true` and no 3-gram satisfies `len3 * 200 >= n`.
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

    let min_req = if enforce_guard {
        (n as u32).div_ceil(200)
    } else {
        0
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

    for v in &mut scratch.two_grams_packed {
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
                for &c0b in &scratch.bnb_touched {
                    let c0 = usize::from(c0b);
                    let len3 = in_bkt[c0];
                    in_bkt[c0] = 0;
                    if len3 > best_len || (!found_any && len3 == best_len) || len3 == best_len {
                        let mut lo3 = starts[c0];
                        for &e in &scratch.two_grams_packed[c0] {
                            let ec = (e >> 20) as usize;
                            if ec >= c1 {
                                break;
                            }
                            lo3 += e & 0xF_FFFF;
                        }
                        if y_cur > c1_start {
                            let mut rj2 = scratch.run_pos.partition_point(|&p| p <= c1_start) - 1;
                            let mut yy2 = c1_start;
                            while yy2 < y_cur {
                                let r_end = scratch.run_pos[rj2 + 1];
                                let step_end = r_end.min(y_cur);
                                if usize::from(scratch.run_byte[rj2]) == c0 {
                                    lo3 += step_end - yy2;
                                }
                                yy2 = step_end;
                                if yy2 == r_end {
                                    rj2 += 1;
                                }
                            }
                        }
                        if !found_any || len3 > best_len || (len3 == best_len && lo3 < best_lo) {
                            found_any = true;
                            best_len = len3;
                            best_lo = lo3;
                        }
                    }
                }
                scratch.bnb_touched.clear();
            }
            y_cur = end2;
        }
    }

    if !found_any || (enforce_guard && best_len < min_req) {
        return Ok(None);
    }
    Ok(Some(Discovery {
        l3: best_lo,
        r3: best_lo + best_len,
        starts,
        counts,
    }))
}

fn build_packed_runs(n: usize, disc: &Discovery, scratch: &mut TrieScratch) {
    let r = scratch.run_byte.len();
    scratch.runs.clear();
    scratch.runs.reserve(r);
    let mut f_cur = disc.starts;
    for i in 0..r {
        let pos = scratch.run_pos[i];
        let end = scratch.run_pos[i + 1];
        let c = scratch.run_byte[i];
        let f_pos = f_cur[usize::from(c)];
        f_cur[usize::from(c)] = f_pos + (end - pos);
        let delta = f_pos.wrapping_sub(pos) & ROW_MASK;
        let packed = (u64::from(c) << 40) | (u64::from(delta) << 20) | u64::from(end);
        scratch.runs.push(packed);
    }

    let nb = (n >> BUCKET_SHIFT) + 1;
    scratch.bucket_run.clear();
    scratch.bucket_run.resize(nb, 0);
    let mut j = 0usize;
    for b in 0..nb {
        let y = (b as u32) << BUCKET_SHIFT;
        while j + 1 < r && scratch.run_pos[j + 1] <= y {
            j += 1;
        }
        scratch.bucket_run[b] = j as u32;
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn push_child_seg(
    lo: u32,
    hi: u32,
    dst: u32,
    c_idx: usize,
    child_nodes: &mut Vec<ChildNode>,
    byte_head: &mut [u32; 256],
    byte_tail: &mut [u32; 256],
    byte_width: &mut [u32; 256],
    byte_touched: &mut Vec<u8>,
) {
    let idx = child_nodes.len() as u32;
    child_nodes.push(ChildNode {
        seg: Seg { lo, hi, dst },
        next: u32::MAX,
    });
    if byte_head[c_idx] == u32::MAX {
        byte_head[c_idx] = idx;
        byte_tail[c_idx] = idx;
        byte_width[c_idx] = hi - lo;
        byte_touched.push(c_idx as u8);
    } else {
        let tail = byte_tail[c_idx] as usize;
        child_nodes[tail].next = idx;
        byte_tail[c_idx] = idx;
        byte_width[c_idx] += hi - lo;
    }
}

#[inline(always)]
fn mint_shortcut_word(
    c: u8,
    word_stack: &[u8],
    word_buf: &mut Vec<u8>,
    kernel: &mut OpenRKernel,
    bits: u32,
    wide_edges: &mut bool,
    stats: &mut TrieStats,
) -> u32 {
    let wlen = 1 + word_stack.len();
    if wlen == 1 {
        return u32::from(c);
    }
    let code = kernel.inline16.len() as u32;
    let max_code = ((u32::MAX >> 1) >> bits) as usize;
    if !*wide_edges && (code as usize) > max_code {
        kernel.upgrade_to_wide(bits);
        *wide_edges = true;
    }
    if wlen <= INLINE {
        let mut v = [0u8; INLINE];
        v[0] = c;
        for (k, &b) in word_stack.iter().rev().enumerate() {
            v[k + 1] = b;
        }
        kernel.inline16.push(v);
        kernel.lens.push(wlen as u8);
        stats.shortcut_bytes_dict += INLINE as u64 + 1;
    } else {
        word_buf.clear();
        word_buf.reserve(wlen);
        word_buf.push(c);
        word_buf.extend(word_stack.iter().rev().copied());
        let s = kernel.spelling.len() as u32;
        kernel.spelling.extend_from_slice(word_buf);
        let e = kernel.spelling.len() as u32;
        kernel.inline16.push(long_slot(s, e));
        kernel.lens.push(LONG);
        stats.shortcut_bytes_dict += wlen as u64 + INLINE as u64 + 1;
    }
    stats.shortcut_words += 1;
    code
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn write_shortcut_span(
    ov_lo: u32,
    ov_hi: u32,
    dst_base: u32,
    code: u32,
    l3: u32,
    a_base_rank: u32,
    bits: u32,
    wide_edges: bool,
    kernel: &mut OpenRKernel,
) {
    let w = (ov_hi - ov_lo) as usize;
    let src0 = (a_base_rank + (ov_lo - l3)) as usize;
    let dst0 = a_base_rank + (dst_base - l3);
    if !wide_edges {
        for (val, e) in ((code << bits) | dst0..).zip(&mut kernel.edges[src0..src0 + w]) {
            *e = val;
        }
    } else {
        kernel.extra[src0..src0 + w].fill(code);
        for (val, e) in (dst0..).zip(&mut kernel.edges[src0..src0 + w]) {
            *e = val;
        }
    }
}

/// Run the exact reuse-gated pruned backward-LF trie (`width >= tau`, `U_1 = 0%`)
/// and overlay every surviving shortcut directly onto `kernel.edges` (and `kernel.extra`
/// if upgraded to wide).
///
/// When `FAST_SINGLE_SEG` is true (`V2`), single-segment nodes contained inside one L-run
/// advance in registers without allocating DFS frames or `child_nodes`.
#[allow(clippy::too_many_arguments)]
pub fn overlay_pruned_trie<const FAST_SINGLE_SEG: bool>(
    disc: &Discovery,
    orig_ptr: u32,
    tau: u32,
    meta: &mut OpenRMeta,
    scratch: &mut TrieScratch,
    kernel: &mut OpenRKernel,
    measure_phases: bool,
) -> TrieStats {
    let mut stats = TrieStats::default();
    let t0 = if measure_phases { thread_cpu_ns() } else { 0 };
    build_packed_runs(meta.n, disc, scratch);
    let t1 = if measure_phases { thread_cpu_ns() } else { 0 };
    stats.table_ns = t1.saturating_sub(t0);

    let l3 = disc.l3;
    let r3 = disc.r3;
    let len3 = r3 - l3;
    if len3 < tau || tau < 2 {
        return stats;
    }

    let orig_outside = orig_ptr < l3 || orig_ptr >= r3;
    let a_base_rank = meta.a_base_rank;
    let bits = meta.bits;
    let mut wide_edges = meta.wide_edges;

    scratch.word_stack.clear();
    scratch.seg_pool.clear();
    scratch.dfs_frames.clear();

    scratch.seg_pool.push(Seg {
        lo: l3,
        hi: r3,
        dst: l3,
    });
    scratch.dfs_frames.push(DfsFrame {
        byte: 0,
        has_byte: false,
        depth: 0,
        seg_start: 0,
        seg_end: 1,
    });

    while let Some(frame) = scratch.dfs_frames.pop() {
        scratch.word_stack.truncate(frame.depth as usize);
        if frame.has_byte {
            scratch.word_stack.push(frame.byte);
        }

        let s_start = frame.seg_start as usize;
        let s_end = frame.seg_end as usize;

        // V2 fast path: single segment completely inside a single L-run -> chain in registers!
        if FAST_SINGLE_SEG && s_end - s_start == 1 {
            let mut seg = scratch.seg_pool[s_start];
            let mut handled_as_single = false;
            loop {
                let mut j = scratch.bucket_run[(seg.lo >> BUCKET_SHIFT) as usize] as usize;
                while (scratch.runs[j] & u64::from(ROW_MASK)) as u32 <= seg.lo {
                    j += 1;
                }
                let run = scratch.runs[j];
                let r_end = (run & u64::from(ROW_MASK)) as u32;
                if seg.hi > r_end {
                    // Spans >= 2 runs: update pool slot and fall through to multi-run split!
                    scratch.seg_pool[s_start] = seg;
                    break;
                }
                stats.fast_single_steps += 1;
                let delta = ((run >> 20) & u64::from(ROW_MASK)) as u32;
                let c = (run >> 40) as u8;
                let w = seg.hi - seg.lo;
                let x0 = seg.lo.wrapping_add(delta) & ROW_MASK;
                let x1 = x0 + w;

                // Does [x0, x1) hit [l3, r3) or orig_ptr?
                let hits_a = x0 < r3 && l3 < x1;
                let hits_p = orig_outside && x0 <= orig_ptr && orig_ptr < x1;
                if !hits_a && !hits_p {
                    // Pure interior single-run transport! Stay in registers!
                    scratch.word_stack.push(c);
                    seg.lo = x0;
                    seg.hi = x1;
                    continue;
                }
                // Touches anchor or orig_ptr: split cleanly right here!
                // Note: w >= tau is guaranteed since we only push frames of width >= tau.
                let mut cur_lo = x0;
                let mut cur_dst = seg.dst;
                // Handle landing piece inside [l3, r3)
                let ov_lo = x0.max(l3);
                let ov_hi = x1.min(r3);
                if ov_lo < ov_hi {
                    let ov_w = ov_hi - ov_lo;
                    if ov_w >= tau && !scratch.word_stack.is_empty() {
                        let code = mint_shortcut_word(
                            c,
                            &scratch.word_stack,
                            &mut scratch.word_buf,
                            kernel,
                            bits,
                            &mut wide_edges,
                            &mut stats,
                        );
                        write_shortcut_span(
                            ov_lo,
                            ov_hi,
                            seg.dst + (ov_lo - x0),
                            code,
                            l3,
                            a_base_rank,
                            bits,
                            wide_edges,
                            kernel,
                        );
                        stats.leaf_intervals += 1;
                        stats.shortcut_rows += u64::from(ov_w);
                    }
                }
                // Collect remaining non-A, non-orig_ptr sub-segments (at most 3 pieces)
                let mut rem_pieces = [Seg {
                    lo: 0,
                    hi: 0,
                    dst: 0,
                }; 3];
                let mut nrem = 0usize;
                let mut rem_total = 0u32;
                let mut add_piece = |plo: u32, phi: u32, pdst: u32| {
                    if plo >= phi {
                        return;
                    }
                    if orig_outside && plo <= orig_ptr && orig_ptr < phi {
                        if plo < orig_ptr {
                            rem_pieces[nrem] = Seg {
                                lo: plo,
                                hi: orig_ptr,
                                dst: pdst,
                            };
                            nrem += 1;
                            rem_total += orig_ptr - plo;
                        }
                        if orig_ptr + 1 < phi {
                            rem_pieces[nrem] = Seg {
                                lo: orig_ptr + 1,
                                hi: phi,
                                dst: pdst + (orig_ptr + 1 - plo),
                            };
                            nrem += 1;
                            rem_total += phi - (orig_ptr + 1);
                        }
                    } else {
                        rem_pieces[nrem] = Seg {
                            lo: plo,
                            hi: phi,
                            dst: pdst,
                        };
                        nrem += 1;
                        rem_total += phi - plo;
                    }
                };
                if ov_lo < ov_hi {
                    add_piece(x0, ov_lo, cur_dst);
                    add_piece(ov_hi, x1, cur_dst + (ov_hi - x0));
                } else {
                    add_piece(cur_lo, x1, cur_dst);
                }
                let _ = &mut cur_lo;
                let _ = &mut cur_dst;
                if rem_total < tau {
                    stats.pruned_branches += 1;
                    scratch.seg_pool.truncate(s_start);
                    handled_as_single = true;
                    break;
                }
                if nrem == 1 {
                    scratch.word_stack.push(c);
                    seg = rem_pieces[0];
                    continue;
                }
                // Multiple remaining pieces for byte `c`: replace current pool slice with child frame
                let next_depth = scratch.word_stack.len() as u32;
                scratch.seg_pool.truncate(s_start);
                let p_start = scratch.seg_pool.len() as u32;
                for item in &rem_pieces[..nrem] {
                    scratch.seg_pool.push(*item);
                }
                let p_end = scratch.seg_pool.len() as u32;
                scratch.dfs_frames.push(DfsFrame {
                    byte: c,
                    has_byte: true,
                    depth: next_depth,
                    seg_start: p_start,
                    seg_end: p_end,
                });
                handled_as_single = true;
                break;
            }
            if handled_as_single {
                continue;
            }
        }

        stats.trie_nodes += 1;
        scratch.child_nodes.clear();
        scratch.byte_touched.clear();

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
                let x0 = a.wrapping_add(delta) & ROW_MASK;
                let w = b - a;
                let x1 = x0 + w;
                let new_dst = seg.dst + (a - seg.lo);
                let c_idx = usize::from(c);

                if orig_outside && x0 <= orig_ptr && orig_ptr < x1 {
                    if x0 < orig_ptr {
                        push_child_seg(
                            x0,
                            orig_ptr,
                            new_dst,
                            c_idx,
                            &mut scratch.child_nodes,
                            &mut scratch.byte_head,
                            &mut scratch.byte_tail,
                            &mut scratch.byte_width,
                            &mut scratch.byte_touched,
                        );
                    }
                    if orig_ptr + 1 < x1 {
                        push_child_seg(
                            orig_ptr + 1,
                            x1,
                            new_dst + (orig_ptr + 1 - x0),
                            c_idx,
                            &mut scratch.child_nodes,
                            &mut scratch.byte_head,
                            &mut scratch.byte_tail,
                            &mut scratch.byte_width,
                            &mut scratch.byte_touched,
                        );
                    }
                } else {
                    push_child_seg(
                        x0,
                        x1,
                        new_dst,
                        c_idx,
                        &mut scratch.child_nodes,
                        &mut scratch.byte_head,
                        &mut scratch.byte_tail,
                        &mut scratch.byte_width,
                        &mut scratch.byte_touched,
                    );
                }
                a = b;
                if a == r_end {
                    j += 1;
                }
            }
            cur_y = a;
        }

        // Reclaim current frame's seg_pool slice before pushing children
        scratch.seg_pool.truncate(s_start);
        let next_depth = scratch.word_stack.len() as u32;

        let ntouched = scratch.byte_touched.len();
        for ti in 0..ntouched {
            let cb = scratch.byte_touched[ti];
            let c_idx = usize::from(cb);
            let head = scratch.byte_head[c_idx];
            let total_w = scratch.byte_width[c_idx];
            scratch.byte_head[c_idx] = u32::MAX;
            scratch.byte_tail[c_idx] = u32::MAX;
            scratch.byte_width[c_idx] = 0;

            // Prune immediately if total width across all pieces for byte `cb` < tau!
            if total_w < tau {
                stats.pruned_branches += 1;
                continue;
            }

            scratch.leaf_pieces.clear();
            let mut leaf_total = 0u32;
            let p_start = scratch.seg_pool.len() as u32;
            let mut rem_total = 0u32;

            let mut cur = head;
            while cur != u32::MAX {
                let cn = scratch.child_nodes[cur as usize];
                let s = cn.seg;
                if s.lo < r3 && l3 < s.hi {
                    let ov_lo = s.lo.max(l3);
                    let ov_hi = s.hi.min(r3);
                    scratch
                        .leaf_pieces
                        .push((ov_lo, ov_hi, s.dst + (ov_lo - s.lo)));
                    leaf_total += ov_hi - ov_lo;
                    if s.lo < ov_lo {
                        scratch.seg_pool.push(Seg {
                            lo: s.lo,
                            hi: ov_lo,
                            dst: s.dst,
                        });
                        rem_total += ov_lo - s.lo;
                    }
                    if ov_hi < s.hi {
                        scratch.seg_pool.push(Seg {
                            lo: ov_hi,
                            hi: s.hi,
                            dst: s.dst + (ov_hi - s.lo),
                        });
                        rem_total += s.hi - ov_hi;
                    }
                } else {
                    scratch.seg_pool.push(s);
                    rem_total += s.hi - s.lo;
                }
                cur = cn.next;
            }

            // Emit shortcuts iff total landing width for this exact word >= tau (`U_1 = 0%`)
            // and word length >= 2 (length-1 words are already exact in OpenR!).
            if leaf_total >= tau && !scratch.word_stack.is_empty() {
                let code = mint_shortcut_word(
                    cb,
                    &scratch.word_stack,
                    &mut scratch.word_buf,
                    kernel,
                    bits,
                    &mut wide_edges,
                    &mut stats,
                );
                for &(ov_lo, ov_hi, dst_base) in &scratch.leaf_pieces {
                    write_shortcut_span(
                        ov_lo,
                        ov_hi,
                        dst_base,
                        code,
                        l3,
                        a_base_rank,
                        bits,
                        wide_edges,
                        kernel,
                    );
                    stats.leaf_intervals += 1;
                }
                stats.shortcut_rows += u64::from(leaf_total);
            }

            if rem_total >= tau {
                let p_end = scratch.seg_pool.len() as u32;
                scratch.dfs_frames.push(DfsFrame {
                    byte: cb,
                    has_byte: true,
                    depth: next_depth,
                    seg_start: p_start,
                    seg_end: p_end,
                });
            } else {
                scratch.seg_pool.truncate(p_start as usize);
                if rem_total > 0 {
                    stats.pruned_branches += 1;
                }
            }
        }
    }

    meta.wide_edges = wide_edges;
    if measure_phases {
        stats.trie_ns = thread_cpu_ns().saturating_sub(t1);
    }
    stats
}

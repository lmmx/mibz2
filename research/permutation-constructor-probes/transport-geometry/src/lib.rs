//! Latent transport geometry of the inverse BWT:
//! exact structural primitives, Theorem 7 online 4-lane bit-31 sentinel consumer,
//! Stage 0 census, and reusable constructors (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

pub mod constructors;
pub mod lf_transport;

use std::collections::BinaryHeap;

pub const ROW_MASK_20: u32 = (1u32 << 20) - 1;
pub const STOP_BIT: u32 = 1u32 << 31;
pub const MAX_UNIFIED_N: usize = 1usize << 20;
pub const MAX_ONLINE_DICT: usize = 2048; // 11-bit wid (0..2047) -> bit 31 free for STOP_BIT!
pub const NUM_ONLINE_LANES: usize = 16;

/// 16-byte aligned dictionary slot: up to 15 literal/shortcut bytes + length.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot16 {
    pub bytes: [u8; 15],
    pub len: u8,
}

/// Maximal run of L: covers L[u_lo..u_lo + len) with symbol `byte`,
/// mapping under LF to F[v_lo..v_lo + len).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LRun {
    pub u_lo: u32,
    pub len: u32,
    pub v_lo: u32,
    pub byte: u8,
}

/// Compact affine segment when source intervals tile a known contiguous I(u):
/// `src_lo` is the prefix sum of `len` starting from `I(u).lo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactSeg {
    pub dst_lo: u32,
    pub len: u32,
}

/// Minimal block geometry extracted from L[0..n].
pub struct BlockData {
    pub l: Vec<u8>,
    pub orig_ptr: usize,
    pub n: usize,
    pub counts: [u32; 256],
    pub starts: [u32; 256],
    pub r: usize,
}

impl BlockData {
    pub fn from_l(l: Vec<u8>, orig_ptr: usize) -> Self {
        let n = l.len();
        let mut counts = [0u32; 256];
        let mut r = 0usize;
        if n > 0 {
            r = 1;
            counts[l[0] as usize] += 1;
            for i in 1..n {
                counts[l[i] as usize] += 1;
                if l[i] != l[i - 1] {
                    r += 1;
                }
            }
        }
        let mut starts = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 {
            starts[c] = acc;
            acc += counts[c];
        }
        Self {
            l,
            orig_ptr,
            n,
            counts,
            starts,
            r,
        }
    }

    pub fn build_l_runs(&self) -> Vec<LRun> {
        let mut runs = Vec::with_capacity(self.r);
        if self.n == 0 {
            return runs;
        }
        let mut bpos = self.starts;
        let mut i = 0usize;
        while i < self.n {
            let b = self.l[i];
            let mut j = i + 1;
            while j < self.n && self.l[j] == b {
                j += 1;
            }
            let len = (j - i) as u32;
            let v_lo = bpos[b as usize];
            bpos[b as usize] += len;
            runs.push(LRun {
                u_lo: i as u32,
                len,
                v_lo,
                byte: b,
            });
            i = j;
        }
        runs
    }

    pub fn build_fl_and_f(&self) -> (Vec<u32>, Vec<u8>) {
        let mut fl = vec![0u32; self.n];
        let mut bpos = self.starts;
        for (y, &c) in self.l.iter().enumerate() {
            let p = bpos[c as usize] as usize;
            bpos[c as usize] += 1;
            fl[p] = y as u32;
        }
        let mut f_byte = vec![0u8; self.n];
        for c in 0..256 {
            let s = self.starts[c] as usize;
            let e = s + self.counts[c] as usize;
            f_byte[s..e].fill(c as u8);
        }
        (fl, f_byte)
    }
}

/// Reusable consumer scratch for online 4-lane bit-31 sentinel stitching (Theorem 7).
pub struct OnlineConsumerScratch {
    pub seg_bufs: Vec<Vec<u8>>,
}

impl Default for OnlineConsumerScratch {
    fn default() -> Self {
        let mut seg_bufs = Vec::with_capacity(NUM_ONLINE_LANES);
        for _ in 0..NUM_ONLINE_LANES {
            seg_bufs.push(Vec::with_capacity(64 * 1024));
        }
        Self { seg_bufs }
    }
}

impl OnlineConsumerScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.seg_bufs.iter().map(|v| v.capacity()).sum()
    }
}

/// Prepared online unified-table representation ready for branchless 1-lane or
/// Theorem 7 guarded 4-lane stitched consumption.
pub struct OnlineUnified16 {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    pub dict: Vec<Slot16>,
    /// Multi-lane guard metadata (populated if `use_multilane == true`).
    pub use_multilane: bool,
    pub prefix_bytes: [u8; 16],
    pub prefix_len: usize,
    /// Early periodic closure detected during `orig_ptr` forward guard walk (`prefix_period > 0`).
    pub prefix_period: usize,
    pub num_starts: usize,
    pub orig_entries: [u32; NUM_ONLINE_LANES],
}

impl Default for OnlineUnified16 {
    fn default() -> Self {
        Self {
            n: 0,
            orig_ptr: 0,
            base: Vec::new(),
            dict: Vec::with_capacity(MAX_ONLINE_DICT),
            use_multilane: false,
            prefix_bytes: [0u8; 16],
            prefix_len: 0,
            prefix_period: 0,
            num_starts: 0,
            orig_entries: [0u32; NUM_ONLINE_LANES],
        }
    }
}

impl OnlineUnified16 {
    pub fn persistent_bytes(&self) -> usize {
        self.base.len() * 4 + self.dict.len() * std::mem::size_of::<Slot16>()
    }
}

/// Theorem 7: Predecessor-guarded bit-31 sentinel setup for 100% online 4-lane stitching.
///
/// Given a valid `base[0..n]` (every entry has bit 31 == 0, `wid < 2048`, max word len `<= max_k <= 15`)
/// and a function `step_fl(row) -> (f_byte, fl_row)` (taking O(1) via `d1` or O(log r) via bands),
/// installs up to `NUM_ONLINE_LANES` stop sentinels in `base` with `max_k` immediate predecessors
/// reverted to 1-byte literals so NO multi-byte shortcut can jump over ANY sentinel.
pub fn install_guarded_sentinels<F>(
    rep: &mut OnlineUnified16,
    max_k: usize,
    min_multilane_n: usize,
    mut step_fl: F,
) where
    F: FnMut(usize) -> (u8, u32),
{
    let n = rep.n;
    rep.use_multilane = false;
    rep.prefix_len = 0;
    rep.prefix_period = 0;
    rep.num_starts = 0;

    if n < min_multilane_n || max_k == 0 || n <= max_k + 2 {
        return;
    }
    debug_assert!(max_k <= 15);

    // Candidate raw starts: r_0 = orig_ptr, r_j = (j * n) / NUM_ONLINE_LANES
    let mut kept_starts = [0usize; NUM_ONLINE_LANES];
    let mut kept_tails = [[(0usize, 0u32); 15]; NUM_ONLINE_LANES];

    // 1. Walk `max_k` forward steps from `orig_ptr` to obtain `s_0 = p^{max_k}(orig_ptr)`.
    let mut cur = rep.orig_ptr;
    for t in 0..max_k {
        let (fb, nxt) = step_fl(cur);
        rep.prefix_bytes[t] = fb;
        kept_tails[0][t] = (cur, (u32::from(fb) << 20) | nxt);
        cur = nxt as usize;
        if cur == rep.orig_ptr {
            // Short periodic cycle of length `t + 1 <= max_k`: solved directly!
            rep.use_multilane = true;
            rep.prefix_len = t + 1;
            rep.prefix_period = t + 1;
            return;
        }
    }
    rep.prefix_len = max_k;
    kept_starts[0] = cur;
    let mut num_kept = 1usize;

    // 2. Pick up to `NUM_ONLINE_LANES - 1` deterministic pseudo-random starts `s_j = p^{max_k}(r_j)`.
    // (Pseudo-random rows avoid BWT clustering so segment lengths balance uniformly across lanes!)
    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..NUM_ONLINE_LANES {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let mut c = r_j;
        for t in 0..max_k {
            let (fb, nxt) = step_fl(c);
            kept_tails[num_kept][t] = (c, (u32::from(fb) << 20) | nxt);
            c = nxt as usize;
        }
        // Deduplicate `s_j` against already kept starts.
        if !kept_starts[..num_kept].contains(&c) {
            kept_starts[num_kept] = c;
            num_kept += 1;
        }
    }

    // 3. Revert ALL `max_k` strict predecessors of EVERY kept start to 1-byte literals.
    // Because `p` is a bijection, this makes jumping over any `kept_starts[j]` impossible!
    for j in 0..num_kept {
        for t in 0..max_k {
            let (row, lit_entry) = kept_tails[j][t];
            rep.base[row] = lit_entry;
        }
    }

    // 4. Save `orig_entry[j]` AFTER reverting guard tails (so even if `s_i` lies in another
    //    start's guard tail, `orig_entry[i]` is safely a 1-byte literal!), then write STOP_BIT.
    for j in 0..num_kept {
        let s = kept_starts[j];
        rep.orig_entries[j] = rep.base[s];
    }
    for j in 0..num_kept {
        let s = kept_starts[j];
        rep.base[s] = STOP_BIT | (j as u32);
    }
    rep.num_starts = num_kept;
    rep.use_multilane = true;
}

/// Branchless 1-lane consumer (used for tiny blocks or 1-lane control).
#[inline(never)]
pub fn consume_online_1lane(rep: &OnlineUnified16, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 16, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x = rep.orig_ptr;
    let mut p = 0usize;
    while p < n {
        let e = base[x];
        let slot = &dict[((e >> 20) & 0x7FF) as usize];
        x = (e & ROW_MASK_20) as usize;
        out[p..p + 15].copy_from_slice(&slot.bytes);
        p += slot.len as usize;
    }
    out.truncate(n);
}

#[inline(always)]
fn ensure_room(buf: &mut Vec<u8>, pos: usize) {
    if pos + 16 > buf.len() {
        let new_len = (buf.len() * 2).max(pos + 4096);
        buf.resize(new_len, 0);
    }
}

/// Theorem 7 online 4-lane bit-31 sentinel stitched consumer (100% exact on periodic,
/// multicycle, fixed-point, and marked-row inputs; zero offline orbit walk!).
#[inline(never)]
pub fn consume_online_4lane(
    rep: &OnlineUnified16,
    scratch: &mut OnlineConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = rep.n;
    if !rep.use_multilane {
        consume_online_1lane(rep, out);
        return;
    }
    if rep.prefix_period > 0 {
        // Short periodic cycle of length `prefix_period <= max_k`
        out.clear();
        out.reserve(n);
        let p = rep.prefix_period;
        while out.len() + p <= n {
            out.extend_from_slice(&rep.prefix_bytes[..p]);
        }
        let rem = n - out.len();
        if rem > 0 {
            out.extend_from_slice(&rep.prefix_bytes[..rem]);
        }
        return;
    }

    let m = rep.num_starts;
    let base = &rep.base;
    let dict = &rep.dict;

    let mut next_lane = [0usize; NUM_ONLINE_LANES];
    let mut seg_len = [0usize; NUM_ONLINE_LANES];
    let mut cur_x = [0usize; NUM_ONLINE_LANES];
    let mut done = [false; NUM_ONLINE_LANES];

    // Step 0 for each lane using its saved `orig_entries[j]`
    for j in 0..m {
        let buf = &mut scratch.seg_bufs[j];
        if buf.len() < 4096 {
            buf.resize(4096, 0);
        }
        let e = rep.orig_entries[j];
        let slot = &dict[(e >> 20) as usize];
        buf[0..15].copy_from_slice(&slot.bytes);
        seg_len[j] = slot.len as usize;
        let nx = (e & ROW_MASK_20) as usize;
        cur_x[j] = nx;
        let probe = base[nx];
        if (probe as i32) < 0 {
            next_lane[j] = (probe & ROW_MASK_20) as usize;
            done[j] = true;
        }
    }

    // Collect unfinished lanes and walk 4 at a time!
    let mut active_ids = [0usize; 4];
    let mut active_cnt = 0usize;
    let mut next_to_launch = 0usize;

    let pick_next =
        |next_to_launch: &mut usize, done: &[bool; NUM_ONLINE_LANES]| -> Option<usize> {
            while *next_to_launch < m {
                let id = *next_to_launch;
                *next_to_launch += 1;
                if !done[id] {
                    return Some(id);
                }
            }
            None
        };

    while active_cnt < 4 {
        if let Some(id) = pick_next(&mut next_to_launch, &done) {
            active_ids[active_cnt] = id;
            active_cnt += 1;
        } else {
            break;
        }
    }

    while active_cnt == 4 {
        let i0 = active_ids[0];
        let i1 = active_ids[1];
        let i2 = active_ids[2];
        let i3 = active_ids[3];
        let mut x0 = cur_x[i0];
        let mut x1 = cur_x[i1];
        let mut x2 = cur_x[i2];
        let mut x3 = cur_x[i3];
        let mut p0 = seg_len[i0];
        let mut p1 = seg_len[i1];
        let mut p2 = seg_len[i2];
        let mut p3 = seg_len[i3];

        // Split borrows of the 4 distinct segment buffers safely!
        // Sort indices? Even simpler: pull the 4 Vecs out by mem::take and put them back!
        let mut b0 = std::mem::take(&mut scratch.seg_bufs[i0]);
        let mut b1 = std::mem::take(&mut scratch.seg_bufs[i1]);
        let mut b2 = std::mem::take(&mut scratch.seg_bufs[i2]);
        let mut b3 = std::mem::take(&mut scratch.seg_bufs[i3]);

        loop {
            ensure_room(&mut b0, p0);
            ensure_room(&mut b1, p1);
            ensure_room(&mut b2, p2);
            ensure_room(&mut b3, p3);
            let lim0 = b0.len() - 16;
            let lim1 = b1.len() - 16;
            let lim2 = b2.len() - 16;
            let lim3 = b3.len() - 16;

            let mut hit_stop = false;
            while p0 <= lim0 && p1 <= lim1 && p2 <= lim2 && p3 <= lim3 {
                let a0 = base[x0];
                let a1 = base[x1];
                let a2 = base[x2];
                let a3 = base[x3];
                if ((a0 | a1 | a2 | a3) as i32) < 0 {
                    hit_stop = true;
                    break;
                }
                x0 = (a0 & ROW_MASK_20) as usize;
                x1 = (a1 & ROW_MASK_20) as usize;
                x2 = (a2 & ROW_MASK_20) as usize;
                x3 = (a3 & ROW_MASK_20) as usize;
                let s0 = &dict[(a0 >> 20) as usize];
                let s1 = &dict[(a1 >> 20) as usize];
                let s2 = &dict[(a2 >> 20) as usize];
                let s3 = &dict[(a3 >> 20) as usize];
                b0[p0..p0 + 15].copy_from_slice(&s0.bytes);
                p0 += s0.len as usize;
                b1[p1..p1 + 15].copy_from_slice(&s1.bytes);
                p1 += s1.len as usize;
                b2[p2..p2 + 15].copy_from_slice(&s2.bytes);
                p2 += s2.len as usize;
                b3[p3..p3 + 15].copy_from_slice(&s3.bytes);
                p3 += s3.len as usize;
            }
            if hit_stop {
                break;
            }
        }

        scratch.seg_bufs[i0] = b0;
        scratch.seg_bufs[i1] = b1;
        scratch.seg_bufs[i2] = b2;
        scratch.seg_bufs[i3] = b3;
        cur_x[i0] = x0;
        cur_x[i1] = x1;
        cur_x[i2] = x2;
        cur_x[i3] = x3;
        seg_len[i0] = p0;
        seg_len[i1] = p1;
        seg_len[i2] = p2;
        seg_len[i3] = p3;

        // Retire any lane that hit a STOP_BIT and refill its slot!
        let mut new_cnt = 0usize;
        let mut next_active = [0usize; 4];
        for slot_k in 0..4 {
            let id = active_ids[slot_k];
            let a = base[cur_x[id]];
            if (a as i32) < 0 {
                next_lane[id] = (a & ROW_MASK_20) as usize;
                done[id] = true;
                if let Some(nid) = pick_next(&mut next_to_launch, &done) {
                    next_active[new_cnt] = nid;
                    new_cnt += 1;
                }
            } else {
                next_active[new_cnt] = id;
                new_cnt += 1;
            }
        }
        active_ids = next_active;
        active_cnt = new_cnt;
    }

    // Drain remaining 1..=3 active lanes (2-lane or 1-lane)
    for slot_k in 0..active_cnt {
        let id = active_ids[slot_k];
        let mut x = cur_x[id];
        let mut p = seg_len[id];
        let mut b = std::mem::take(&mut scratch.seg_bufs[id]);
        loop {
            ensure_room(&mut b, p);
            let lim = b.len() - 16;
            let mut hit_stop = false;
            while p <= lim {
                let a = base[x];
                if (a as i32) < 0 {
                    next_lane[id] = (a & ROW_MASK_20) as usize;
                    hit_stop = true;
                    break;
                }
                x = (a & ROW_MASK_20) as usize;
                let s = &dict[(a >> 20) as usize];
                b[p..p + 15].copy_from_slice(&s.bytes);
                p += s.len as usize;
            }
            if hit_stop {
                break;
            }
        }
        scratch.seg_bufs[id] = b;
        seg_len[id] = p;
    }

    // Assemble the exact cycle starting at `orig_ptr`:
    // First emit `prefix_bytes[0..prefix_len]` (`orig_ptr .. s_0`), then follow
    // `0 -> next_lane[0] -> ... -> 0` (whose total length is `period`, ending with `prefix_bytes`!).
    out.clear();
    out.reserve(n);
    let pref = rep.prefix_len;
    out.extend_from_slice(&rep.prefix_bytes[..pref]);

    let mut period = 0usize;
    let mut cur_lane = 0usize;
    loop {
        let sl = seg_len[cur_lane];
        out.extend_from_slice(&scratch.seg_bufs[cur_lane][..sl]);
        period += sl;
        cur_lane = next_lane[cur_lane];
        if cur_lane == 0 {
            break;
        }
    }
    // `out` now holds `prefix_bytes (len pref)` + `cycle_rotated (len period)` = `period + pref` bytes,
    // where the trailing `pref` bytes duplicate `prefix_bytes[..pref]`.
    debug_assert_eq!(out.len(), period + pref);
    out.truncate(period);

    // If periodic (`period < n`), repeat the exact cycle to fill `n` bytes!
    if period < n {
        let mut filled = period;
        while filled < n {
            let chunk = (n - filled).min(filled);
            out.extend_from_within(0..chunk);
            filled += chunk;
        }
    } else if period > n {
        out.truncate(n);
    }
}

/// Depth-k census summary from exact run-space Weiner global level induction (Theorem 3).
#[derive(Clone, Debug, Default)]
pub struct DepthCensus {
    pub k: usize,
    pub total_segs: u64,
    pub wide2_rows: u64,
    pub wide4_rows: u64,
    pub active_words_t4: u64,
    pub active_rows_t4: u64,
    pub active_segs_t4: u64,
    pub active_words_t16: u64,
    pub active_rows_t16: u64,
    pub active_segs_t16: u64,
    pub active_words_t64: u64,
    pub active_rows_t64: u64,
    pub active_segs_t64: u64,
    pub level_merge_steps: u64,
}

pub fn run_global_depth_census(blk: &BlockData, max_k: usize) -> Vec<DepthCensus> {
    let runs = blk.build_l_runs();
    let mut out = Vec::with_capacity(max_k);
    let mut words_lo: Vec<u32> = vec![0];
    let mut words_len: Vec<u32> = vec![blk.n as u32];
    let mut words_seg_end: Vec<u32> = vec![1];
    let mut segs: Vec<CompactSeg> = vec![CompactSeg {
        dst_lo: 0,
        len: blk.n as u32,
    }];

    let mut b_words_lo: Vec<Vec<u32>> = vec![Vec::new(); 256];
    let mut b_words_len: Vec<Vec<u32>> = vec![Vec::new(); 256];
    let mut b_words_seg_cnt: Vec<Vec<u32>> = vec![Vec::new(); 256];
    let mut b_segs: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];

    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut child_src_lo = [0u32; 256];
    let mut child_len = [0u32; 256];
    let mut child_seg_cnt = [0u32; 256];

    for k in 1..=max_k {
        for c in 0..256 {
            b_words_lo[c].clear();
            b_words_len[c].clear();
            b_words_seg_cnt[c].clear();
            b_segs[c].clear();
        }
        let mut r_idx = 0usize;
        let mut seg_start = 0usize;
        let mut merge_steps = 0u64;

        for w_idx in 0..words_lo.len() {
            let i_lo = words_lo[w_idx];
            let i_hi = i_lo + words_len[w_idx];
            let seg_end = words_seg_end[w_idx] as usize;
            while r_idx < runs.len() && runs[r_idx].u_lo + runs[r_idx].len <= i_lo {
                r_idx += 1;
            }
            touched.clear();
            let mut s_i = seg_start;
            let mut cur_s_lo = i_lo;
            let mut x = i_lo;
            let mut ri = r_idx;
            while x < i_hi {
                let s = segs[s_i];
                let s_hi = cur_s_lo + s.len;
                let r = runs[ri];
                let r_hi = r.u_lo + r.len;
                let x_end = s_hi.min(r_hi).min(i_hi);
                let piece_len = x_end - x;
                merge_steps += 1;
                let c = r.byte as usize;
                if !touched_flag[c] {
                    touched_flag[c] = true;
                    touched.push(c);
                    child_src_lo[c] = r.v_lo + (x - r.u_lo);
                    child_len[c] = 0;
                    child_seg_cnt[c] = 0;
                }
                child_len[c] += piece_len;
                child_seg_cnt[c] += 1;
                b_segs[c].push(CompactSeg {
                    dst_lo: s.dst_lo + (x - cur_s_lo),
                    len: piece_len,
                });
                x = x_end;
                if x == s_hi {
                    cur_s_lo = s_hi;
                    s_i += 1;
                }
                if x == r_hi {
                    ri += 1;
                }
            }
            r_idx = ri;
            for &c in &touched {
                touched_flag[c] = false;
                b_words_lo[c].push(child_src_lo[c]);
                b_words_len[c].push(child_len[c]);
                b_words_seg_cnt[c].push(child_seg_cnt[c]);
            }
            seg_start = seg_end;
        }

        words_lo.clear();
        words_len.clear();
        words_seg_end.clear();
        segs.clear();

        let mut dc = DepthCensus {
            k,
            level_merge_steps: merge_steps,
            ..Default::default()
        };
        let mut seg_acc = 0u32;
        for c in 0..256 {
            let mut s_off = 0usize;
            for i in 0..b_words_lo[c].len() {
                let wlen = b_words_len[c][i];
                let scnt = b_words_seg_cnt[c][i];
                words_lo.push(b_words_lo[c][i]);
                words_len.push(wlen);
                seg_acc += scnt;
                words_seg_end.push(seg_acc);
                let slice = &b_segs[c][s_off..s_off + scnt as usize];
                for &seg in slice {
                    if seg.len >= 2 {
                        dc.wide2_rows += u64::from(seg.len);
                    }
                    if seg.len >= 4 {
                        dc.wide4_rows += u64::from(seg.len);
                    }
                }
                segs.extend_from_slice(slice);
                s_off += scnt as usize;
                if wlen >= 4 {
                    dc.active_words_t4 += 1;
                    dc.active_rows_t4 += u64::from(wlen);
                    dc.active_segs_t4 += u64::from(scnt);
                }
                if wlen >= 16 {
                    dc.active_words_t16 += 1;
                    dc.active_rows_t16 += u64::from(wlen);
                    dc.active_segs_t16 += u64::from(scnt);
                }
                if wlen >= 64 {
                    dc.active_words_t64 += 1;
                    dc.active_rows_t64 += u64::from(wlen);
                    dc.active_segs_t64 += u64::from(scnt);
                }
            }
        }
        dc.total_segs = segs.len() as u64;
        out.push(dc);
    }
    out
}

#[derive(Clone, Debug)]
pub struct TransportCand {
    pub lo: u32,
    pub len_occ: u32,
    pub word_len: u8,
    pub word: [u8; 15],
    pub seg_start: u32,
    pub seg_cnt: u32,
}

pub struct PrunedWeinerResult {
    pub cands: Vec<TransportCand>,
    pub segs: Vec<CompactSeg>,
    pub total_merge_steps: u64,
    pub total_active_rows: u64,
    pub total_interm_segs: u64,
    pub total_words_expanded: u64,
}

pub fn discover_pruned_weiner(blk: &BlockData, max_len: usize, tau: u32) -> PrunedWeinerResult {
    let runs = blk.build_l_runs();
    #[derive(Clone)]
    struct ActiveWord {
        lo: u32,
        len_occ: u32,
        word: [u8; 15],
        word_len: u8,
        seg_start: u32,
        seg_cnt: u32,
    }
    let mut cur_words: Vec<ActiveWord> = Vec::with_capacity(256);
    let mut cur_segs: Vec<CompactSeg> = Vec::with_capacity(blk.r);
    let mut r_by_byte: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    for r in &runs {
        r_by_byte[r.byte as usize].push(CompactSeg {
            dst_lo: r.u_lo,
            len: r.len,
        });
    }
    for c in 0..256 {
        let cnt = blk.counts[c];
        if cnt >= tau {
            let ss = cur_segs.len() as u32;
            let sc = r_by_byte[c].len() as u32;
            cur_segs.extend_from_slice(&r_by_byte[c]);
            let mut word = [0u8; 15];
            word[0] = c as u8;
            cur_words.push(ActiveWord {
                lo: blk.starts[c],
                len_occ: cnt,
                word,
                word_len: 1,
                seg_start: ss,
                seg_cnt: sc,
            });
        }
    }

    let mut all_cands: Vec<TransportCand> = Vec::new();
    let mut all_segs: Vec<CompactSeg> = Vec::new();
    let mut total_merge_steps = blk.r as u64;
    let mut total_active_rows = 0u64;
    let mut total_interm_segs = cur_segs.len() as u64;
    let mut total_words_expanded = 0u64;

    let mut b_words: Vec<Vec<ActiveWord>> = vec![Vec::new(); 256];
    let mut b_segs: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut child_src_lo = [0u32; 256];
    let mut child_len = [0u32; 256];
    let mut child_seg_start = [0u32; 256];
    let mut child_seg_cnt = [0u32; 256];

    for depth in 2..=max_len {
        if cur_words.is_empty() {
            break;
        }
        for c in 0..256 {
            b_words[c].clear();
            b_segs[c].clear();
        }
        let mut r_idx = 0usize;
        for aw in &cur_words {
            total_words_expanded += 1;
            total_active_rows += u64::from(aw.len_occ);
            let i_lo = aw.lo;
            let i_hi = i_lo + aw.len_occ;
            if r_idx < runs.len() && runs[r_idx].u_lo + runs[r_idx].len <= i_lo {
                let mut step = 1usize;
                while r_idx + step < runs.len()
                    && runs[r_idx + step].u_lo + runs[r_idx + step].len <= i_lo
                {
                    r_idx += step;
                    step <<= 1;
                }
                let hi_bound = (r_idx + step).min(runs.len());
                let mut lo_b = r_idx;
                let mut hi_b = hi_bound;
                while lo_b < hi_b {
                    let mid = lo_b + (hi_b - lo_b) / 2;
                    if runs[mid].u_lo + runs[mid].len <= i_lo {
                        lo_b = mid + 1;
                    } else {
                        hi_b = mid;
                    }
                }
                r_idx = lo_b;
            }
            touched.clear();
            let mut s_i = aw.seg_start as usize;
            let mut cur_s_lo = i_lo;
            let mut x = i_lo;
            let mut ri = r_idx;
            while x < i_hi {
                let s = cur_segs[s_i];
                let s_hi = cur_s_lo + s.len;
                let r = runs[ri];
                let r_hi = r.u_lo + r.len;
                let x_end = s_hi.min(r_hi).min(i_hi);
                let piece_len = x_end - x;
                total_merge_steps += 1;
                let c = r.byte as usize;
                if !touched_flag[c] {
                    touched_flag[c] = true;
                    touched.push(c);
                    child_src_lo[c] = r.v_lo + (x - r.u_lo);
                    child_len[c] = 0;
                    child_seg_start[c] = b_segs[c].len() as u32;
                    child_seg_cnt[c] = 0;
                }
                child_len[c] += piece_len;
                child_seg_cnt[c] += 1;
                b_segs[c].push(CompactSeg {
                    dst_lo: s.dst_lo + (x - cur_s_lo),
                    len: piece_len,
                });
                x = x_end;
                if x == s_hi {
                    cur_s_lo = s_hi;
                    s_i += 1;
                }
                if x == r_hi {
                    ri += 1;
                }
            }
            r_idx = ri;
            for &c in &touched {
                touched_flag[c] = false;
                let clen = child_len[c];
                let scnt = child_seg_cnt[c];
                let sstart = child_seg_start[c] as usize;
                if clen >= tau {
                    let mut nw = [0u8; 15];
                    nw[0] = c as u8;
                    nw[1..depth].copy_from_slice(&aw.word[..depth - 1]);
                    b_words[c].push(ActiveWord {
                        lo: child_src_lo[c],
                        len_occ: clen,
                        word: nw,
                        word_len: depth as u8,
                        seg_start: sstart as u32,
                        seg_cnt: scnt,
                    });
                } else {
                    b_segs[c].truncate(sstart);
                }
            }
        }
        cur_words.clear();
        cur_segs.clear();
        for c in 0..256 {
            for aw in &b_words[c] {
                let slice = &b_segs[c][aw.seg_start as usize..(aw.seg_start + aw.seg_cnt) as usize];
                let new_ss = cur_segs.len() as u32;
                cur_segs.extend_from_slice(slice);
                let all_ss = all_segs.len() as u32;
                all_segs.extend_from_slice(slice);
                all_cands.push(TransportCand {
                    lo: aw.lo,
                    len_occ: aw.len_occ,
                    word_len: aw.word_len,
                    word: aw.word,
                    seg_start: all_ss,
                    seg_cnt: aw.seg_cnt,
                });
                cur_words.push(ActiveWord {
                    lo: aw.lo,
                    len_occ: aw.len_occ,
                    word: aw.word,
                    word_len: aw.word_len,
                    seg_start: new_ss,
                    seg_cnt: aw.seg_cnt,
                });
            }
        }
        total_interm_segs += cur_segs.len() as u64;
    }

    PrunedWeinerResult {
        cands: all_cands,
        segs: all_segs,
        total_merge_steps,
        total_active_rows,
        total_interm_segs,
        total_words_expanded,
    }
}

pub fn exact_fm_binary_split_evals(segs: &[CompactSeg], n: u32) -> u64 {
    if segs.is_empty() || n == 0 {
        return 2;
    }
    fn rec(a: u32, b: u32, segs: &[CompactSeg]) -> u64 {
        let mut inside = 0u32;
        for s in segs {
            let lo = s.dst_lo.max(a);
            let hi = (s.dst_lo + s.len).min(b);
            if lo < hi {
                inside += hi - lo;
            }
        }
        if inside == 0 || inside == b - a {
            return 0;
        }
        let mid = a + (b - a) / 2;
        let left_end = segs.partition_point(|s| s.dst_lo < mid);
        let right_start = segs.partition_point(|s| s.dst_lo + s.len <= mid);
        1 + rec(a, mid, &segs[..left_end]) + rec(mid, b, &segs[right_start..])
    }
    2 + rec(0, n, segs)
}

#[derive(Clone, Copy, Debug)]
pub enum ScoreMode {
    GainOnly,
    GainPerSeg,
}

#[derive(Clone, Debug, Default)]
pub struct SelectionCensus {
    pub selected_words: u64,
    pub selected_occ_sum: u64,
    pub selected_seg_sum: u64,
    pub selected_fl_chase_hops: u64,
    pub selected_fm_rank_queries: u64,
    pub consumer_visits: u64,
    pub short_bytes: u64,
    pub total_bytes_n: u64,
    pub written_rows: u64,
    pub written_segs: u64,
}

pub fn eval_selection_census(
    blk: &BlockData,
    expected: &[u8],
    wr: &PrunedWeinerResult,
    max_shortcuts: usize,
    tau: u32,
    mode: ScoreMode,
) -> SelectionCensus {
    let n = blk.n;
    let (fl, f_byte) = blk.build_fl_and_f();
    let mut base: Vec<u32> = (0..n)
        .map(|i| (u32::from(f_byte[i]) << 20) | fl[i])
        .collect();
    let mut assigned_len = vec![1u8; n];
    let mut heap: BinaryHeap<(u64, u8, usize)> = BinaryHeap::with_capacity(wr.cands.len());
    for (idx, c) in wr.cands.iter().enumerate() {
        let gain = u64::from(c.len_occ) * u64::from(c.word_len - 1);
        let score = match mode {
            ScoreMode::GainOnly => gain,
            ScoreMode::GainPerSeg => (gain * 1024) / (u64::from(c.seg_cnt) + 4),
        };
        heap.push((score, c.word_len, idx));
    }
    let mut dict_bytes: Vec<([u8; 15], u8)> = Vec::with_capacity(256 + max_shortcuts);
    for c in 0..256usize {
        let mut b = [0u8; 15];
        b[0] = c as u8;
        dict_bytes.push((b, 1));
    }
    let mut sc = SelectionCensus {
        total_bytes_n: n as u64,
        ..Default::default()
    };
    while dict_bytes.len() - 256 < max_shortcuts {
        let Some((est, _, idx)) = heap.pop() else {
            break;
        };
        if est == 0 {
            break;
        }
        let c = &wr.cands[idx];
        let lo = c.lo as usize;
        let hi = lo + c.len_occ as usize;
        let mut actual_gain = 0u64;
        let mut gaining_rows = 0u32;
        for &al in &assigned_len[lo..hi] {
            if c.word_len > al {
                actual_gain += u64::from(c.word_len - al);
                gaining_rows += 1;
            }
        }
        if gaining_rows < tau {
            continue;
        }
        let actual_score = match mode {
            ScoreMode::GainOnly => actual_gain,
            ScoreMode::GainPerSeg => (actual_gain * 1024) / (u64::from(c.seg_cnt) + 4),
        };
        if actual_score < est {
            heap.push((actual_score, c.word_len, idx));
            continue;
        }
        let wid = dict_bytes.len() as u32;
        dict_bytes.push((c.word, c.word_len));
        let segs = &wr.segs[c.seg_start as usize..(c.seg_start + c.seg_cnt) as usize];
        sc.selected_words += 1;
        sc.selected_occ_sum += u64::from(c.len_occ);
        sc.selected_seg_sum += u64::from(c.seg_cnt);
        sc.selected_fl_chase_hops += u64::from(c.len_occ) * u64::from(c.word_len);
        let fm_evals = exact_fm_binary_split_evals(segs, n as u32);
        sc.selected_fm_rank_queries += fm_evals * u64::from(c.word_len);
        let mut src = lo;
        for &seg in segs {
            let slen = seg.len as usize;
            let dst = seg.dst_lo;
            let mut touched_seg = false;
            for j in 0..slen {
                let x = src + j;
                if c.word_len > assigned_len[x] {
                    assigned_len[x] = c.word_len;
                    base[x] = (wid << 20) | (dst + j as u32);
                    sc.written_rows += 1;
                    touched_seg = true;
                }
            }
            if touched_seg {
                sc.written_segs += 1;
            }
            src += slen;
        }
    }
    let mut out = Vec::with_capacity(n + 16);
    let mut x = blk.orig_ptr;
    while out.len() < n {
        let e = base[x];
        let id = (e >> 20) as usize;
        let (w, wlen) = dict_bytes[id];
        let take = (wlen as usize).min(n - out.len());
        out.extend_from_slice(&w[..take]);
        sc.consumer_visits += 1;
        if id >= 256 {
            sc.short_bytes += take as u64;
        }
        x = (e & ROW_MASK_20) as usize;
    }
    assert_eq!(out, expected, "transport-filled UnifiedTagFl16 mismatch!");
    sc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constructors::*;

    fn brute_decode(l: &[u8], orig_ptr: usize) -> Vec<u8> {
        let blk = BlockData::from_l(l.to_vec(), orig_ptr);
        let (fl, f_byte) = blk.build_fl_and_f();
        let mut out = Vec::with_capacity(blk.n);
        let mut x = orig_ptr;
        for _ in 0..blk.n {
            out.push(f_byte[x]);
            x = fl[x] as usize;
        }
        out
    }

    #[test]
    fn exhaustive_binary_all_constructors_and_multilane() {
        let mut rep = OnlineUnified16::default();
        let mut cscratch = OnlineConsumerScratch::default();
        let mut bscratch = BuildScratch::default();
        let mut band_rep = BandNativeMap::default();
        let mut out = Vec::new();

        // Exhaustive binary L for n = 1..=7, ALL orig_ptr, including periodic/multicycle/fixed-points!
        let mut cases = 0usize;
        for n in 1..=7usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let mut counts = [0u32; 256];
                for &b in &l {
                    counts[b as usize] += 1;
                }
                for orig_ptr in 0..n {
                    let expected = brute_decode(&l, orig_ptr);

                    // Force multi-lane threshold down to 4 in test via direct sentinel check on v1/v2/v3/v4!
                    build_ctrl_fl_online(&l, &counts, orig_ptr, &mut rep, 4);
                    consume_online_4lane(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "ctrl_fl_online mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v1_adj2_direct(&l, &counts, orig_ptr, 2, &mut bscratch, &mut rep, 4);
                    consume_online_4lane(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "v1_adj2 mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v2_adj3_fused(&l, &counts, orig_ptr, 2, 2, &mut bscratch, &mut rep, 4);
                    consume_online_4lane(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "v2_adj3 mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v3_adj4_layered(
                        &l,
                        &counts,
                        orig_ptr,
                        4,
                        2,
                        2,
                        &mut bscratch,
                        &mut rep,
                        4,
                    );
                    consume_online_4lane(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "v3_adj4 mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v4_weiner_runspace(
                        &l,
                        &counts,
                        orig_ptr,
                        4,
                        2,
                        &mut bscratch,
                        &mut rep,
                        4,
                    );
                    consume_online_4lane(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "v4_weiner mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v5_band_native(&l, &counts, orig_ptr, 4, 2, &mut bscratch, &mut band_rep);
                    consume_v5_band_native(&band_rep, &mut out);
                    assert_eq!(
                        out, expected,
                        "v5_band mismatch n={n} mask={mask} p={orig_ptr}"
                    );

                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 1538);
    }

    #[test]
    fn seeded_multicycle_periodic_stress_all_constructors() {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };

        let mut rep = OnlineUnified16::default();
        let mut cscratch = OnlineConsumerScratch::default();
        let mut bscratch = BuildScratch::default();
        let mut band_rep = BandNativeMap::default();
        let mut out = Vec::new();

        for case in 0..300usize {
            let n = 16 + (next_u64() as usize % 400);
            let sigma = match case % 4 {
                0 => 2,
                1 => 4,
                2 => 16,
                _ => 64,
            };
            let mut l = Vec::with_capacity(n);
            if case % 5 == 0 {
                // Periodic L -> multicycle / short-period orbits
                let pat_len = 2 + (next_u64() as usize % 7);
                let pat: Vec<u8> = (0..pat_len)
                    .map(|_| (next_u64() as usize % sigma) as u8)
                    .collect();
                for i in 0..n {
                    l.push(pat[i % pat_len]);
                }
            } else if case % 5 == 1 {
                // Run-heavy L
                while l.len() < n {
                    let b = (next_u64() as usize % sigma) as u8;
                    let rlen = 1 + (next_u64() as usize % 20);
                    for _ in 0..rlen.min(n - l.len()) {
                        l.push(b);
                    }
                }
            } else {
                for _ in 0..n {
                    l.push((next_u64() as usize % sigma) as u8);
                }
            }
            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            let orig_ptr = next_u64() as usize % n;
            let expected = brute_decode(&l, orig_ptr);

            build_ctrl_fl_online(&l, &counts, orig_ptr, &mut rep, 16);
            consume_online_4lane(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v1_adj2_direct(&l, &counts, orig_ptr, 2, &mut bscratch, &mut rep, 16);
            consume_online_4lane(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v2_adj3_fused(&l, &counts, orig_ptr, 2, 4, &mut bscratch, &mut rep, 16);
            consume_online_4lane(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v3_adj4_layered(&l, &counts, orig_ptr, 4, 2, 4, &mut bscratch, &mut rep, 16);
            consume_online_4lane(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v4_weiner_runspace(&l, &counts, orig_ptr, 6, 2, &mut bscratch, &mut rep, 16);
            consume_online_4lane(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v5_band_native(&l, &counts, orig_ptr, 6, 2, &mut bscratch, &mut band_rep);
            consume_v5_band_native(&band_rep, &mut out);
            assert_eq!(out, expected);

            if case < 40 {
                build_ref_2257_bwt(&l, &counts, orig_ptr, 15, 2, &mut rep, 16);
                consume_online_4lane(&rep, &mut cscratch, &mut out);
                assert_eq!(out, expected);
            }
        }
    }

    #[test]
    fn exhaustive_and_seeded_backward_lf_transport() {
        use crate::lf_transport::*;
        let mut rep = OnlineLfUnified16::default();
        let mut bscratch = LfBuildScratch::default();
        let mut cscratch = LfConsumerScratch::default();
        let mut out = Vec::new();

        // Exhaustive binary n=1..=7, all orig_ptr, forced multilane (both 4-lane and 8-lane!)
        let mut cases = 0usize;
        for n in 1..=7usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let mut counts = [0u32; 256];
                for &b in &l {
                    counts[b as usize] += 1;
                }
                for orig_ptr in 0..n {
                    let expected = brute_decode(&l, orig_ptr);

                    build_ctrl_lf_online(&l, &counts, orig_ptr, LF_LANES_4, &mut rep, 4);
                    consume_lf_multilane::<4>(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "ctrl_lf 4lane n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v6_lf2_hot42(
                        &l,
                        &counts,
                        orig_ptr,
                        LF_LANES_8,
                        &mut bscratch,
                        &mut rep,
                        4,
                    );
                    consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
                    assert_eq!(out, expected, "v6_lf2 8lane n={n} mask={mask} p={orig_ptr}");

                    build_v6b_lf2_runopt(
                        &l,
                        &counts,
                        orig_ptr,
                        LF_LANES_8,
                        &mut bscratch,
                        &mut rep,
                        4,
                    );
                    consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
                    assert_eq!(
                        out, expected,
                        "v6b_lf2 8lane n={n} mask={mask} p={orig_ptr}"
                    );

                    build_v7_lf3_hot(
                        &l,
                        &counts,
                        orig_ptr,
                        LF_LANES_8,
                        &mut bscratch,
                        &mut rep,
                        4,
                    );
                    consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
                    assert_eq!(out, expected, "v7_lf3 8lane n={n} mask={mask} p={orig_ptr}");

                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 1538);

        // Seeded multicycle/periodic/larger-alphabet stress (n up to 512, sigma up to 256!)
        let mut rng = 0xD1B5_4A32_D192_ED03u64;
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for case in 0..300usize {
            let n = 16 + (next_u64() as usize % 500);
            let sigma = match case % 5 {
                0 => 2,
                1 => 8,
                2 => 42,
                3 => 96,
                _ => 256,
            };
            let mut l = Vec::with_capacity(n);
            if case % 5 == 0 {
                let pat_len = 2 + (next_u64() as usize % 9);
                let pat: Vec<u8> = (0..pat_len)
                    .map(|_| (next_u64() as usize % sigma) as u8)
                    .collect();
                for i in 0..n {
                    l.push(pat[i % pat_len]);
                }
            } else {
                for _ in 0..n {
                    l.push((next_u64() as usize % sigma) as u8);
                }
            }
            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            let orig_ptr = next_u64() as usize % n;
            let expected = brute_decode(&l, orig_ptr);

            build_ctrl_lf_online(&l, &counts, orig_ptr, LF_LANES_8, &mut rep, 16);
            consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v6_lf2_hot42(
                &l,
                &counts,
                orig_ptr,
                LF_LANES_4,
                &mut bscratch,
                &mut rep,
                16,
            );
            consume_lf_multilane::<4>(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v6b_lf2_runopt(
                &l,
                &counts,
                orig_ptr,
                LF_LANES_8,
                &mut bscratch,
                &mut rep,
                16,
            );
            consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);

            build_v7_lf3_hot(
                &l,
                &counts,
                orig_ptr,
                LF_LANES_8,
                &mut bscratch,
                &mut rep,
                16,
            );
            consume_lf_multilane::<8>(&rep, &mut cscratch, &mut out);
            assert_eq!(out, expected);
        }
    }
}

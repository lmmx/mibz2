//! Theorem 8: Backward-LF Adjoint Gather Transport (`v6_lf2_hot42`, `v6b_lf2_runopt`, `v7_lf3_hot`)
//! with deterministic pseudo-random segment starts (`32` segments), `8 KiB` branchless `u32`
//! 2-byte dictionary, and matched unhandicapped 4/8-lane Theorem 7 consumers (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use crate::{Slot16, MAX_ONLINE_DICT, MAX_UNIFIED_N, ROW_MASK_20, STOP_BIT};

pub const LF_LANES_4: usize = 16;
pub const LF_LANES_8: usize = 32;
const MAX_LF_LANES: usize = 32;

#[derive(Default)]
pub struct LfBuildScratch {
    pub lf1: Vec<u32>,
    pub lf2: Vec<u32>,
    pub last_peak_scratch: usize,
    pub last_dict_shortcuts: usize,
    pub last_bailed_guard: bool,
}

pub struct LfConsumerScratch {
    pub seg_bufs: Vec<Vec<u8>>,
}

impl Default for LfConsumerScratch {
    fn default() -> Self {
        let mut seg_bufs = Vec::with_capacity(MAX_LF_LANES);
        for _ in 0..MAX_LF_LANES {
            seg_bufs.push(Vec::with_capacity(64 * 1024));
        }
        Self { seg_bufs }
    }
}

impl LfConsumerScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.seg_bufs.iter().map(|v| v.capacity()).sum()
    }
}

pub struct OnlineLfUnified16 {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    pub dict: Vec<Slot16>,
    /// Compact 4 B/slot (`8 KiB` L1d-resident) branchless emitter for `k <= 2`:
    /// `len == 1`: `(1 << 16) | (c << 8)`
    /// `len == 2`: `(2 << 16) | (c1 << 8) | c2` (forward bytes `[c2, c1]`)
    pub dict_u32: Vec<u32>,
    pub is_k2_only: bool,
    pub use_multilane: bool,
    pub suffix_bytes: [u8; 16],
    pub suffix_len: usize,
    pub suffix_period: usize,
    pub num_starts: usize,
    pub orig_entries: [u32; MAX_LF_LANES],
}

impl Default for OnlineLfUnified16 {
    fn default() -> Self {
        Self {
            n: 0,
            orig_ptr: 0,
            base: Vec::new(),
            dict: Vec::with_capacity(MAX_ONLINE_DICT),
            dict_u32: Vec::with_capacity(MAX_ONLINE_DICT),
            is_k2_only: false,
            use_multilane: false,
            suffix_bytes: [0u8; 16],
            suffix_len: 0,
            suffix_period: 0,
            num_starts: 0,
            orig_entries: [0u32; MAX_LF_LANES],
        }
    }
}

impl OnlineLfUnified16 {
    pub fn persistent_bytes(&self) -> usize {
        if self.is_k2_only {
            self.base.len() * 4 + self.dict_u32.len() * 4
        } else {
            self.base.len() * 4 + self.dict.len() * std::mem::size_of::<Slot16>()
        }
    }
}

#[inline(always)]
fn prefix_starts(counts: &[u32; 256]) -> [u32; 256] {
    let mut starts = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    starts
}

#[inline(always)]
fn init_literal_dict(dict: &mut Vec<Slot16>, dict_u32: &mut Vec<u32>) {
    dict.clear();
    dict_u32.clear();
    for c in 0..256usize {
        let mut bytes = [0u8; 15];
        bytes[0] = c as u8;
        dict.push(Slot16 { bytes, len: 1 });
        dict_u32.push((1u32 << 16) | ((c as u32) << 8));
    }
}

/// Theorem 7 sentinel installation in backward-LF orientation with deterministic pseudo-random
/// segment starts (matching `mibz2::bwt::Segmented`'s uniform segment-length balance!).
fn install_lf_sentinels<F>(
    rep: &mut OnlineLfUnified16,
    max_k: usize,
    num_lanes: usize,
    min_multilane_n: usize,
    mut step_lf: F,
) where
    F: FnMut(usize) -> (u8, u32),
{
    let n = rep.n;
    rep.use_multilane = false;
    rep.suffix_len = 0;
    rep.suffix_period = 0;
    rep.num_starts = 0;
    if n < min_multilane_n || max_k == 0 || n <= max_k + 2 {
        return;
    }
    debug_assert!(max_k <= 15 && num_lanes <= MAX_LF_LANES);

    let mut kept_starts = [0usize; MAX_LF_LANES];
    let mut kept_tails = [[(0usize, 0u32); 15]; MAX_LF_LANES];

    let mut rev_buf = [0u8; 16];
    let mut cur = rep.orig_ptr;
    for t in 0..max_k {
        let (lb, nxt) = step_lf(cur);
        rev_buf[t] = lb;
        kept_tails[0][t] = (cur, (u32::from(lb) << 20) | nxt);
        cur = nxt as usize;
        if cur == rep.orig_ptr {
            let p = t + 1;
            for k in 0..p {
                rep.suffix_bytes[k] = rev_buf[p - 1 - k];
            }
            rep.use_multilane = true;
            rep.suffix_len = p;
            rep.suffix_period = p;
            return;
        }
    }
    for k in 0..max_k {
        rep.suffix_bytes[k] = rev_buf[max_k - 1 - k];
    }
    rep.suffix_len = max_k;
    kept_starts[0] = cur;
    let mut num_kept = 1usize;

    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..num_lanes {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let mut c = r_j;
        for t in 0..max_k {
            let (lb, nxt) = step_lf(c);
            kept_tails[num_kept][t] = (c, (u32::from(lb) << 20) | nxt);
            c = nxt as usize;
        }
        if !kept_starts[..num_kept].contains(&c) {
            kept_starts[num_kept] = c;
            num_kept += 1;
        }
    }

    for j in 0..num_kept {
        for t in 0..max_k {
            let (row, lit_entry) = kept_tails[j][t];
            rep.base[row] = lit_entry;
        }
    }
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

/// Matched unhandicapped online backward-LF depth-1 control (8-byte run-skipping sequential
/// `build_lf` + pseudo-random `32` segment sentinels + direct zero-dict 1-byte consumer!).
pub fn build_ctrl_lf_online(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_lanes: usize,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let mut bpos = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    rep.is_k2_only = true;
    init_literal_dict(&mut rep.dict, &mut rep.dict_u32);

    // 8-byte run-skipping sequential write (matching `mibz2::bwt::build_lf`, zero unsafe!)
    let base = &mut rep.base;
    let mut i = 0usize;
    while i + 8 <= n {
        let chunk: [u8; 8] = l[i..i + 8].try_into().unwrap();
        let w = u64::from_le_bytes(chunk);
        if w == w.rotate_left(8) {
            let c = chunk[0] as usize;
            let s = bpos[c];
            bpos[c] = s + 8;
            let bv = ((c as u32) << 20) | s;
            let dst = &mut base[i..i + 8];
            dst[0] = bv;
            dst[1] = bv + 1;
            dst[2] = bv + 2;
            dst[3] = bv + 3;
            dst[4] = bv + 4;
            dst[5] = bv + 5;
            dst[6] = bv + 6;
            dst[7] = bv + 7;
        } else {
            let dst = &mut base[i..i + 8];
            for k in 0..8 {
                let c = chunk[k] as usize;
                let s = bpos[c];
                bpos[c] = s + 1;
                dst[k] = ((c as u32) << 20) | s;
            }
        }
        i += 8;
    }
    while i < n {
        let c = l[i] as usize;
        let s = bpos[c];
        bpos[c] = s + 1;
        base[i] = ((c as u32) << 20) | s;
        i += 1;
    }

    let mut s_entries = [0u32; MAX_LF_LANES];
    let mut s_rows = [0usize; MAX_LF_LANES];
    rep.use_multilane = false;
    rep.suffix_len = 0;
    rep.suffix_period = 0;
    rep.num_starts = 0;
    if n < min_multilane_n || n <= 3 {
        return;
    }
    let e0 = rep.base[orig_ptr];
    rep.suffix_bytes[0] = (e0 >> 20) as u8;
    let s0 = (e0 & ROW_MASK_20) as usize;
    if s0 == orig_ptr {
        rep.use_multilane = true;
        rep.suffix_len = 1;
        rep.suffix_period = 1;
        return;
    }
    rep.suffix_len = 1;
    s_rows[0] = s0;
    let mut num_kept = 1usize;
    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..num_lanes {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let s = (rep.base[r_j] & ROW_MASK_20) as usize;
        if !s_rows[..num_kept].contains(&s) {
            s_rows[num_kept] = s;
            num_kept += 1;
        }
    }
    for j in 0..num_kept {
        s_entries[j] = rep.base[s_rows[j]];
    }
    for j in 0..num_kept {
        rep.orig_entries[j] = s_entries[j];
        rep.base[s_rows[j]] = STOP_BIT | (j as u32);
    }
    rep.num_starts = num_kept;
    rep.use_multilane = true;
}

/// Variant 6 (`v6_lf2_hot42`): Theorem 8 Backward-LF Adjoint Gather Depth-2 (`8 KiB` `dict_u32`!).
pub fn build_v6_lf2_hot42(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_lanes: usize,
    scratch: &mut LfBuildScratch,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    rep.is_k2_only = true;
    init_literal_dict(&mut rep.dict, &mut rep.dict_u32);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    for c in 0..256usize {
        order[c] = (counts[c], c as u8);
    }
    order.select_nth_unstable_by(42, |a, b| b.0.cmp(&a.0));
    let mut hot_bytes = [0u8; 42];
    let mut rank42 = [42u8; 256];
    let mut hot_cnt = 0usize;
    let mut hot_sum = 0u64;
    for &(cnt, b) in &order[..42] {
        if cnt == 0 {
            continue;
        }
        rank42[b as usize] = hot_cnt as u8;
        hot_bytes[hot_cnt] = b;
        hot_cnt += 1;
        hot_sum += u64::from(cnt);
    }

    if n < min_multilane_n.max(5) || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * 55)
    {
        scratch.last_bailed_guard = true;
        scratch.last_peak_scratch = 0;
        build_ctrl_lf_online(l, counts, orig_ptr, num_lanes, rep, min_multilane_n);
        return;
    }

    for r1 in 0..hot_cnt {
        let c1 = hot_bytes[r1];
        for r2 in 0..hot_cnt {
            let c2 = hot_bytes[r2];
            let mut bytes = [0u8; 15];
            bytes[0] = c2;
            bytes[1] = c1;
            rep.dict.push(Slot16 { bytes, len: 2 });
            rep.dict_u32
                .push((2u32 << 16) | (u32::from(c1) << 8) | u32::from(c2));
        }
    }
    scratch.last_dict_shortcuts = hot_cnt * hot_cnt;

    scratch.lf1.resize(n, 0);
    {
        let mut bpos = starts;
        let lf1 = &mut scratch.lf1;
        for y in 0..n {
            let c = l[y] as usize;
            let nxt = bpos[c];
            bpos[c] = nxt + 1;
            lf1[y] = (u32::from(rank42[c]) << 20) | nxt;
        }
    }

    {
        let mut bpos = starts;
        let lf1 = &scratch.lf1;
        let base = &mut rep.base;
        let stride = hot_cnt as u32;
        for y in 0..n {
            let c1 = l[y] as usize;
            let r1 = u32::from(rank42[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 1;
            if r1 < stride {
                let e2 = lf1[x as usize];
                let r2 = e2 >> 20;
                if r2 < stride {
                    let wid = 256 + r1 * stride + r2;
                    base[y] = (wid << 20) | (e2 & ROW_MASK_20);
                    continue;
                }
            }
            base[y] = ((c1 as u32) << 20) | x;
        }
    }

    scratch.last_peak_scratch = n * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_lanes, min_multilane_n, |row| {
        (l[row], lf1_ref[row] & ROW_MASK_20)
    });
}

/// Variant 6b (`v6b_lf2_runopt`): Theorem 8 Backward-LF Depth-2 with 8-byte run-chunk fast paths
/// in BOTH Pass 1 AND Pass 2 (exploiting contiguous `lf1[x..x+8]` on runs of `L`!) + `8 KiB` `dict_u32`!
pub fn build_v6b_lf2_runopt(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_lanes: usize,
    scratch: &mut LfBuildScratch,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    rep.is_k2_only = true;
    init_literal_dict(&mut rep.dict, &mut rep.dict_u32);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    for c in 0..256usize {
        order[c] = (counts[c], c as u8);
    }
    order.select_nth_unstable_by(42, |a, b| b.0.cmp(&a.0));
    let mut hot_bytes = [0u8; 42];
    let mut rank42 = [42u8; 256];
    let mut hot_cnt = 0usize;
    let mut hot_sum = 0u64;
    for &(cnt, b) in &order[..42] {
        if cnt == 0 {
            continue;
        }
        rank42[b as usize] = hot_cnt as u8;
        hot_bytes[hot_cnt] = b;
        hot_cnt += 1;
        hot_sum += u64::from(cnt);
    }
    if n < min_multilane_n.max(5) || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * 55)
    {
        scratch.last_bailed_guard = true;
        scratch.last_peak_scratch = 0;
        build_ctrl_lf_online(l, counts, orig_ptr, num_lanes, rep, min_multilane_n);
        return;
    }

    for r1 in 0..hot_cnt {
        let c1 = hot_bytes[r1];
        for r2 in 0..hot_cnt {
            let c2 = hot_bytes[r2];
            let mut bytes = [0u8; 15];
            bytes[0] = c2;
            bytes[1] = c1;
            rep.dict.push(Slot16 { bytes, len: 2 });
            rep.dict_u32
                .push((2u32 << 16) | (u32::from(c1) << 8) | u32::from(c2));
        }
    }
    scratch.last_dict_shortcuts = hot_cnt * hot_cnt;

    // Pass 1: 8-byte run-skipping sequential write
    scratch.lf1.resize(n, 0);
    {
        let mut bpos = starts;
        let lf1 = &mut scratch.lf1;
        let mut i = 0usize;
        while i + 8 <= n {
            let chunk: [u8; 8] = l[i..i + 8].try_into().unwrap();
            let w = u64::from_le_bytes(chunk);
            if w == w.rotate_left(8) {
                let c = chunk[0] as usize;
                let s = bpos[c];
                bpos[c] = s + 8;
                let bv = (u32::from(rank42[c]) << 20) | s;
                let dst = &mut lf1[i..i + 8];
                dst[0] = bv;
                dst[1] = bv + 1;
                dst[2] = bv + 2;
                dst[3] = bv + 3;
                dst[4] = bv + 4;
                dst[5] = bv + 5;
                dst[6] = bv + 6;
                dst[7] = bv + 7;
            } else {
                let dst = &mut lf1[i..i + 8];
                for k in 0..8 {
                    let c = chunk[k] as usize;
                    let s = bpos[c];
                    bpos[c] = s + 1;
                    dst[k] = (u32::from(rank42[c]) << 20) | s;
                }
            }
            i += 8;
        }
        while i < n {
            let c = l[i] as usize;
            let s = bpos[c];
            bpos[c] = s + 1;
            lf1[i] = (u32::from(rank42[c]) << 20) | s;
            i += 1;
        }
    }

    // Pass 2: 8-byte run-chunk contiguous gather + cold-byte load skip!
    let stride = hot_cnt as u32;
    let mut r1_base = [0u32; 256];
    for c in 0..256usize {
        let r1 = u32::from(rank42[c]);
        r1_base[c] = if r1 < stride {
            (256 + r1 * stride) << 20
        } else {
            u32::MAX
        };
    }

    {
        let mut bpos = starts;
        let lf1 = &scratch.lf1;
        let base = &mut rep.base;
        let mut i = 0usize;
        while i + 8 <= n {
            let chunk: [u8; 8] = l[i..i + 8].try_into().unwrap();
            let w = u64::from_le_bytes(chunk);
            if w == w.rotate_left(8) {
                let c = chunk[0] as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + 8) as u32;
                let rb = r1_base[c];
                let dst = &mut base[i..i + 8];
                if rb != u32::MAX {
                    let src = &lf1[x..x + 8];
                    let lit_tag = (c as u32) << 20;
                    for k in 0..8 {
                        let e2 = src[k];
                        let r2 = e2 >> 20;
                        dst[k] = if r2 < stride {
                            (rb + (r2 << 20)) | (e2 & ROW_MASK_20)
                        } else {
                            lit_tag | ((x + k) as u32)
                        };
                    }
                } else {
                    let lit_base = ((c as u32) << 20) | (x as u32);
                    for k in 0..8 {
                        dst[k] = lit_base + k as u32;
                    }
                }
            } else {
                let dst = &mut base[i..i + 8];
                for k in 0..8 {
                    let c = chunk[k] as usize;
                    let x = bpos[c];
                    bpos[c] = x + 1;
                    let rb = r1_base[c];
                    if rb != u32::MAX {
                        let e2 = lf1[x as usize];
                        let r2 = e2 >> 20;
                        if r2 < stride {
                            dst[k] = (rb + (r2 << 20)) | (e2 & ROW_MASK_20);
                            continue;
                        }
                    }
                    dst[k] = ((c as u32) << 20) | x;
                }
            }
            i += 8;
        }
        while i < n {
            let c = l[i] as usize;
            let x = bpos[c];
            bpos[c] = x + 1;
            let rb = r1_base[c];
            if rb != u32::MAX {
                let e2 = lf1[x as usize];
                let r2 = e2 >> 20;
                if r2 < stride {
                    base[i] = (rb + (r2 << 20)) | (e2 & ROW_MASK_20);
                    i += 1;
                    continue;
                }
            }
            base[i] = ((c as u32) << 20) | x;
            i += 1;
        }
    }

    scratch.last_peak_scratch = n * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_lanes, min_multilane_n, |row| {
        (l[row], lf1_ref[row] & ROW_MASK_20)
    });
}

/// Variant 7 (`v7_lf3_hot`): Theorem 8 Backward-LF Adjoint Gather Depth-3.
pub fn build_v7_lf3_hot(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_lanes: usize,
    scratch: &mut LfBuildScratch,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    rep.is_k2_only = false;
    init_literal_dict(&mut rep.dict, &mut rep.dict_u32);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    for c in 0..256usize {
        order[c] = (counts[c], c as u8);
    }
    order.select_nth_unstable_by(28, |a, b| b.0.cmp(&a.0));
    order[..28].sort_unstable_by_key(|a| std::cmp::Reverse(a.0));

    let mut hot_bytes = [0u8; 28];
    let mut rank28 = [28u8; 256];
    let mut hot28 = 0usize;
    let mut hot28_sum = 0u64;
    for &(cnt, b) in &order[..28] {
        if cnt == 0 {
            continue;
        }
        rank28[b as usize] = hot28 as u8;
        hot_bytes[hot28] = b;
        hot28 += 1;
        hot28_sum += u64::from(cnt);
    }
    if n < min_multilane_n.max(6) || hot28 == 0 || (n >= 4096 && hot28_sum * 100 < (n as u64) * 50)
    {
        scratch.last_bailed_guard = true;
        scratch.last_peak_scratch = 0;
        build_ctrl_lf_online(l, counts, orig_ptr, num_lanes, rep, min_multilane_n);
        return;
    }
    let hot10 = hot28.min(10);

    for r1 in 0..hot28 {
        let c1 = hot_bytes[r1];
        for r2 in 0..hot28 {
            let c2 = hot_bytes[r2];
            let mut bytes = [0u8; 15];
            bytes[0] = c2;
            bytes[1] = c1;
            rep.dict.push(Slot16 { bytes, len: 2 });
        }
    }
    let base3 = rep.dict.len() as u32;
    for r1 in 0..hot10 {
        let c1 = hot_bytes[r1];
        for r2 in 0..hot10 {
            let c2 = hot_bytes[r2];
            for r3 in 0..hot10 {
                let c3 = hot_bytes[r3];
                let mut bytes = [0u8; 15];
                bytes[0] = c3;
                bytes[1] = c2;
                bytes[2] = c1;
                rep.dict.push(Slot16 { bytes, len: 3 });
            }
        }
    }
    scratch.last_dict_shortcuts = rep.dict.len() - 256;

    scratch.lf1.resize(n, 0);
    {
        let mut bpos = starts;
        let lf1 = &mut scratch.lf1;
        for y in 0..n {
            let c = l[y] as usize;
            let s = bpos[c];
            bpos[c] = s + 1;
            lf1[y] = (u32::from(rank28[c]) << 20) | s;
        }
    }

    scratch.lf2.resize(n, 0);
    let h10 = hot10 as u32;
    let h10_sq = h10 * h10;
    {
        let mut bpos = starts;
        let lf1 = &scratch.lf1;
        let lf2 = &mut scratch.lf2;
        for y in 0..n {
            let c1 = l[y] as usize;
            let r1 = u32::from(rank28[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 1;
            let e2 = lf1[x as usize];
            let r2 = e2 >> 20;
            let code = if r1 < h10 && r2 < h10 {
                r1 * h10 + r2
            } else {
                h10_sq
            };
            lf2[y] = (code << 20) | (e2 & ROW_MASK_20);
        }
    }

    {
        let mut bpos = starts;
        let lf1 = &scratch.lf1;
        let lf2 = &scratch.lf2;
        let base = &mut rep.base;
        let h28 = hot28 as u32;
        for y in 0..n {
            let c1 = l[y] as usize;
            let r1 = u32::from(rank28[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 1;
            if r1 < h10 {
                let e3 = lf2[x as usize];
                let code23 = e3 >> 20;
                if code23 < h10_sq {
                    let wid = base3 + r1 * h10_sq + code23;
                    base[y] = (wid << 20) | (e3 & ROW_MASK_20);
                    continue;
                }
            }
            if r1 < h28 {
                let e2 = lf1[x as usize];
                let r2 = e2 >> 20;
                if r2 < h28 {
                    let wid = 256 + r1 * h28 + r2;
                    base[y] = (wid << 20) | (e2 & ROW_MASK_20);
                    continue;
                }
            }
            base[y] = ((c1 as u32) << 20) | x;
        }
    }

    scratch.last_peak_scratch = n * 8;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 3, num_lanes, min_multilane_n, |row| {
        (l[row], lf1_ref[row] & ROW_MASK_20)
    });
}

#[inline(never)]
pub fn consume_lf_1lane(rep: &OnlineLfUnified16, out: &mut Vec<u8>) {
    let n = rep.n;
    if n == 0 {
        out.clear();
        return;
    }
    let total = n + 16;
    out.resize(total, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut y = rep.orig_ptr;
    let mut pos = total;
    let mut emitted = 0usize;
    loop {
        let e = base[y];
        let slot = &dict[((e >> 20) & 0x7FF) as usize];
        y = (e & ROW_MASK_20) as usize;
        let len = slot.len as usize;
        if emitted + len <= n {
            pos -= len;
            out[pos..pos + len].copy_from_slice(&slot.bytes[..len]);
            emitted += len;
        } else {
            let rem = n - emitted;
            pos -= rem;
            out[pos..pos + rem].copy_from_slice(&slot.bytes[len - rem..len]);
            emitted = n;
        }
        if y == rep.orig_ptr || emitted >= n {
            break;
        }
    }
    let period = emitted;
    out.copy_within(pos..total, 0);
    out.truncate(period);
    if period < n {
        let mut filled = period;
        while filled < n {
            let chunk = (n - filled).min(filled);
            out.extend_from_within(0..chunk);
            filled += chunk;
        }
    }
}

#[inline(always)]
fn ensure_back_room(buf: &mut Vec<u8>, pos: &mut usize) {
    if *pos < 16 {
        let old_len = buf.len();
        let add = old_len.max(4096);
        buf.resize(old_len + add, 0);
        buf.copy_within(*pos..old_len, *pos + add);
        *pos += add;
    }
}

/// 100% BRANCHLESS 2-byte emitter using `8 KiB` L1d-resident `dict_u32`:
/// writes 2 bytes `[d & 0xFF, (d >> 8) & 0xFF]` at `buf[p-2..p]` and subtracts `d >> 16` (`1` or `2`).
#[inline(always)]
fn emit_back_u32(buf: &mut [u8], pos: &mut usize, d: u32) {
    let p = *pos;
    buf[p - 2] = d as u8;
    buf[p - 1] = (d >> 8) as u8;
    *pos = p - (d >> 16) as usize;
}

/// General branchless emitter for `len in 1..=15` (`Slot16`): right-aligned or slice copy.
#[inline(always)]
fn emit_back_slot(buf: &mut [u8], pos: &mut usize, slot: &Slot16) {
    let len = slot.len as usize;
    let new_pos = *pos - len;
    buf[new_pos..*pos].copy_from_slice(&slot.bytes[..len]);
    *pos = new_pos;
}

/// Specialized branchless `k <= 2` multi-lane consumer (`8 KiB` `dict_u32`, ZERO branches in hot loop!).
/// Also dispatches `is_k2_only == false` cleanly to the `Slot16` loop!
#[inline(never)]
pub fn consume_lf_multilane<const LANES: usize>(
    rep: &OnlineLfUnified16,
    scratch: &mut LfConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = rep.n;
    if !rep.use_multilane {
        consume_lf_1lane(rep, out);
        return;
    }
    if rep.suffix_period > 0 {
        out.clear();
        out.reserve(n);
        let p = rep.suffix_period;
        while out.len() + p <= n {
            out.extend_from_slice(&rep.suffix_bytes[..p]);
        }
        let rem = n - out.len();
        if rem > 0 {
            out.extend_from_slice(&rep.suffix_bytes[..rem]);
        }
        return;
    }

    let m = rep.num_starts;
    let base = &rep.base;
    let dict = &rep.dict;
    let dict_u32 = &rep.dict_u32;
    let fast_u32 = rep.is_k2_only;

    let mut next_lane = [0usize; MAX_LF_LANES];
    let mut pos_arr = [0usize; MAX_LF_LANES];
    let mut cur_y = [0usize; MAX_LF_LANES];
    let mut done = [false; MAX_LF_LANES];

    for j in 0..m {
        let buf = &mut scratch.seg_bufs[j];
        if buf.len() < 8192 {
            buf.resize(8192, 0);
        }
        let mut pos = buf.len();
        let e = rep.orig_entries[j];
        if fast_u32 {
            emit_back_u32(buf, &mut pos, dict_u32[(e >> 20) as usize]);
        } else {
            emit_back_slot(buf, &mut pos, &dict[(e >> 20) as usize]);
        }
        pos_arr[j] = pos;
        let ny = (e & ROW_MASK_20) as usize;
        cur_y[j] = ny;
        let probe = base[ny];
        if (probe as i32) < 0 {
            next_lane[j] = (probe & ROW_MASK_20) as usize;
            done[j] = true;
        }
    }

    let mut active_ids = [0usize; 8];
    let mut active_cnt = 0usize;
    let mut next_to_launch = 0usize;

    let pick_next = |next_to_launch: &mut usize, done: &[bool; MAX_LF_LANES]| -> Option<usize> {
        while *next_to_launch < m {
            let id = *next_to_launch;
            *next_to_launch += 1;
            if !done[id] {
                return Some(id);
            }
        }
        None
    };

    while active_cnt < LANES {
        if let Some(id) = pick_next(&mut next_to_launch, &done) {
            active_ids[active_cnt] = id;
            active_cnt += 1;
        } else {
            break;
        }
    }

    if LANES == 8 {
        while active_cnt == 8 {
            let ids = active_ids;
            let mut y = [
                cur_y[ids[0]],
                cur_y[ids[1]],
                cur_y[ids[2]],
                cur_y[ids[3]],
                cur_y[ids[4]],
                cur_y[ids[5]],
                cur_y[ids[6]],
                cur_y[ids[7]],
            ];
            let mut p = [
                pos_arr[ids[0]],
                pos_arr[ids[1]],
                pos_arr[ids[2]],
                pos_arr[ids[3]],
                pos_arr[ids[4]],
                pos_arr[ids[5]],
                pos_arr[ids[6]],
                pos_arr[ids[7]],
            ];
            let mut bufs: [Vec<u8>; 8] =
                std::array::from_fn(|k| std::mem::take(&mut scratch.seg_bufs[ids[k]]));

            if fast_u32 {
                loop {
                    for k in 0..8 {
                        ensure_back_room(&mut bufs[k], &mut p[k]);
                    }
                    let mut hit_stop = false;
                    while p[0] >= 16
                        && p[1] >= 16
                        && p[2] >= 16
                        && p[3] >= 16
                        && p[4] >= 16
                        && p[5] >= 16
                        && p[6] >= 16
                        && p[7] >= 16
                    {
                        let a0 = base[y[0]];
                        let a1 = base[y[1]];
                        let a2 = base[y[2]];
                        let a3 = base[y[3]];
                        let a4 = base[y[4]];
                        let a5 = base[y[5]];
                        let a6 = base[y[6]];
                        let a7 = base[y[7]];
                        if ((a0 | a1 | a2 | a3 | a4 | a5 | a6 | a7) as i32) < 0 {
                            hit_stop = true;
                            break;
                        }
                        y[0] = (a0 & ROW_MASK_20) as usize;
                        y[1] = (a1 & ROW_MASK_20) as usize;
                        y[2] = (a2 & ROW_MASK_20) as usize;
                        y[3] = (a3 & ROW_MASK_20) as usize;
                        y[4] = (a4 & ROW_MASK_20) as usize;
                        y[5] = (a5 & ROW_MASK_20) as usize;
                        y[6] = (a6 & ROW_MASK_20) as usize;
                        y[7] = (a7 & ROW_MASK_20) as usize;
                        emit_back_u32(&mut bufs[0], &mut p[0], dict_u32[(a0 >> 20) as usize]);
                        emit_back_u32(&mut bufs[1], &mut p[1], dict_u32[(a1 >> 20) as usize]);
                        emit_back_u32(&mut bufs[2], &mut p[2], dict_u32[(a2 >> 20) as usize]);
                        emit_back_u32(&mut bufs[3], &mut p[3], dict_u32[(a3 >> 20) as usize]);
                        emit_back_u32(&mut bufs[4], &mut p[4], dict_u32[(a4 >> 20) as usize]);
                        emit_back_u32(&mut bufs[5], &mut p[5], dict_u32[(a5 >> 20) as usize]);
                        emit_back_u32(&mut bufs[6], &mut p[6], dict_u32[(a6 >> 20) as usize]);
                        emit_back_u32(&mut bufs[7], &mut p[7], dict_u32[(a7 >> 20) as usize]);
                    }
                    if hit_stop {
                        break;
                    }
                }
            } else {
                loop {
                    for k in 0..8 {
                        ensure_back_room(&mut bufs[k], &mut p[k]);
                    }
                    let mut hit_stop = false;
                    while p[0] >= 16
                        && p[1] >= 16
                        && p[2] >= 16
                        && p[3] >= 16
                        && p[4] >= 16
                        && p[5] >= 16
                        && p[6] >= 16
                        && p[7] >= 16
                    {
                        let a0 = base[y[0]];
                        let a1 = base[y[1]];
                        let a2 = base[y[2]];
                        let a3 = base[y[3]];
                        let a4 = base[y[4]];
                        let a5 = base[y[5]];
                        let a6 = base[y[6]];
                        let a7 = base[y[7]];
                        if ((a0 | a1 | a2 | a3 | a4 | a5 | a6 | a7) as i32) < 0 {
                            hit_stop = true;
                            break;
                        }
                        y[0] = (a0 & ROW_MASK_20) as usize;
                        y[1] = (a1 & ROW_MASK_20) as usize;
                        y[2] = (a2 & ROW_MASK_20) as usize;
                        y[3] = (a3 & ROW_MASK_20) as usize;
                        y[4] = (a4 & ROW_MASK_20) as usize;
                        y[5] = (a5 & ROW_MASK_20) as usize;
                        y[6] = (a6 & ROW_MASK_20) as usize;
                        y[7] = (a7 & ROW_MASK_20) as usize;
                        emit_back_slot(&mut bufs[0], &mut p[0], &dict[(a0 >> 20) as usize]);
                        emit_back_slot(&mut bufs[1], &mut p[1], &dict[(a1 >> 20) as usize]);
                        emit_back_slot(&mut bufs[2], &mut p[2], &dict[(a2 >> 20) as usize]);
                        emit_back_slot(&mut bufs[3], &mut p[3], &dict[(a3 >> 20) as usize]);
                        emit_back_slot(&mut bufs[4], &mut p[4], &dict[(a4 >> 20) as usize]);
                        emit_back_slot(&mut bufs[5], &mut p[5], &dict[(a5 >> 20) as usize]);
                        emit_back_slot(&mut bufs[6], &mut p[6], &dict[(a6 >> 20) as usize]);
                        emit_back_slot(&mut bufs[7], &mut p[7], &dict[(a7 >> 20) as usize]);
                    }
                    if hit_stop {
                        break;
                    }
                }
            }

            for k in 0..8 {
                scratch.seg_bufs[ids[k]] = std::mem::take(&mut bufs[k]);
                cur_y[ids[k]] = y[k];
                pos_arr[ids[k]] = p[k];
            }

            let mut new_cnt = 0usize;
            let mut next_active = [0usize; 8];
            for k in 0..8 {
                let id = ids[k];
                let a = base[cur_y[id]];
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
    }

    while active_cnt >= 4 {
        let i0 = active_ids[0];
        let i1 = active_ids[1];
        let i2 = active_ids[2];
        let i3 = active_ids[3];
        let mut y0 = cur_y[i0];
        let mut y1 = cur_y[i1];
        let mut y2 = cur_y[i2];
        let mut y3 = cur_y[i3];
        let mut p0 = pos_arr[i0];
        let mut p1 = pos_arr[i1];
        let mut p2 = pos_arr[i2];
        let mut p3 = pos_arr[i3];
        let mut b0 = std::mem::take(&mut scratch.seg_bufs[i0]);
        let mut b1 = std::mem::take(&mut scratch.seg_bufs[i1]);
        let mut b2 = std::mem::take(&mut scratch.seg_bufs[i2]);
        let mut b3 = std::mem::take(&mut scratch.seg_bufs[i3]);

        if fast_u32 {
            loop {
                ensure_back_room(&mut b0, &mut p0);
                ensure_back_room(&mut b1, &mut p1);
                ensure_back_room(&mut b2, &mut p2);
                ensure_back_room(&mut b3, &mut p3);
                let mut hit_stop = false;
                while p0 >= 16 && p1 >= 16 && p2 >= 16 && p3 >= 16 {
                    let a0 = base[y0];
                    let a1 = base[y1];
                    let a2 = base[y2];
                    let a3 = base[y3];
                    if ((a0 | a1 | a2 | a3) as i32) < 0 {
                        hit_stop = true;
                        break;
                    }
                    y0 = (a0 & ROW_MASK_20) as usize;
                    y1 = (a1 & ROW_MASK_20) as usize;
                    y2 = (a2 & ROW_MASK_20) as usize;
                    y3 = (a3 & ROW_MASK_20) as usize;
                    emit_back_u32(&mut b0, &mut p0, dict_u32[(a0 >> 20) as usize]);
                    emit_back_u32(&mut b1, &mut p1, dict_u32[(a1 >> 20) as usize]);
                    emit_back_u32(&mut b2, &mut p2, dict_u32[(a2 >> 20) as usize]);
                    emit_back_u32(&mut b3, &mut p3, dict_u32[(a3 >> 20) as usize]);
                }
                if hit_stop {
                    break;
                }
            }
        } else {
            loop {
                ensure_back_room(&mut b0, &mut p0);
                ensure_back_room(&mut b1, &mut p1);
                ensure_back_room(&mut b2, &mut p2);
                ensure_back_room(&mut b3, &mut p3);
                let mut hit_stop = false;
                while p0 >= 16 && p1 >= 16 && p2 >= 16 && p3 >= 16 {
                    let a0 = base[y0];
                    let a1 = base[y1];
                    let a2 = base[y2];
                    let a3 = base[y3];
                    if ((a0 | a1 | a2 | a3) as i32) < 0 {
                        hit_stop = true;
                        break;
                    }
                    y0 = (a0 & ROW_MASK_20) as usize;
                    y1 = (a1 & ROW_MASK_20) as usize;
                    y2 = (a2 & ROW_MASK_20) as usize;
                    y3 = (a3 & ROW_MASK_20) as usize;
                    emit_back_slot(&mut b0, &mut p0, &dict[(a0 >> 20) as usize]);
                    emit_back_slot(&mut b1, &mut p1, &dict[(a1 >> 20) as usize]);
                    emit_back_slot(&mut b2, &mut p2, &dict[(a2 >> 20) as usize]);
                    emit_back_slot(&mut b3, &mut p3, &dict[(a3 >> 20) as usize]);
                }
                if hit_stop {
                    break;
                }
            }
        }

        scratch.seg_bufs[i0] = b0;
        scratch.seg_bufs[i1] = b1;
        scratch.seg_bufs[i2] = b2;
        scratch.seg_bufs[i3] = b3;
        cur_y[i0] = y0;
        cur_y[i1] = y1;
        cur_y[i2] = y2;
        cur_y[i3] = y3;
        pos_arr[i0] = p0;
        pos_arr[i1] = p1;
        pos_arr[i2] = p2;
        pos_arr[i3] = p3;

        let mut new_cnt = 0usize;
        let mut next_active = [0usize; 8];
        for k in 0..4 {
            let id = active_ids[k];
            let a = base[cur_y[id]];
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
        for k in 4..active_cnt {
            next_active[new_cnt] = active_ids[k];
            new_cnt += 1;
        }
        active_ids = next_active;
        active_cnt = new_cnt;
    }

    for k in 0..active_cnt {
        let id = active_ids[k];
        let mut y = cur_y[id];
        let mut p = pos_arr[id];
        let mut b = std::mem::take(&mut scratch.seg_bufs[id]);
        loop {
            ensure_back_room(&mut b, &mut p);
            let mut hit_stop = false;
            while p >= 16 {
                let a = base[y];
                if (a as i32) < 0 {
                    next_lane[id] = (a & ROW_MASK_20) as usize;
                    hit_stop = true;
                    break;
                }
                y = (a & ROW_MASK_20) as usize;
                if fast_u32 {
                    emit_back_u32(&mut b, &mut p, dict_u32[(a >> 20) as usize]);
                } else {
                    emit_back_slot(&mut b, &mut p, &dict[(a >> 20) as usize]);
                }
            }
            if hit_stop {
                break;
            }
        }
        scratch.seg_bufs[id] = b;
        pos_arr[id] = p;
    }

    let mut chain = [0usize; MAX_LF_LANES];
    let mut chain_len = 0usize;
    let mut cur_l = 0usize;
    loop {
        chain[chain_len] = cur_l;
        chain_len += 1;
        cur_l = next_lane[cur_l];
        if cur_l == 0 {
            break;
        }
    }

    out.clear();
    out.reserve(n + rep.suffix_len);
    for &id in chain[..chain_len].iter().rev() {
        let b = &scratch.seg_bufs[id];
        out.extend_from_slice(&b[pos_arr[id]..]);
    }
    let period = out.len();
    let suf = rep.suffix_len;
    out.copy_within(suf..period, 0);
    out[period - suf..period].copy_from_slice(&rep.suffix_bytes[..suf]);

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

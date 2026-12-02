//! Online transport-geometry constructors and matched controls (`#![forbid(unsafe_code)]`).
//!
//! Variants:
//! - `build_ctrl_fl_online`: standard `FL` scatter + Theorem 7 bit-31 sentinel 4-lane setup.
//! - `build_ref_2257_bwt`: #2257 `select_unified_shortcuts` (`S-BWT` FL-chasing constructor).
//! - `build_v1_adj2_direct`: Fused Adjoint Depth-2 (Theorem 4 + Theorem 6 + Theorem 7).
//! - `build_v2_adj3_fused`: Layered Adjoint Depth-3 fused single-pass scatter into `base`.
//! - `build_v3_adj4_layered`: Selective Layered Adjoint Depth-4..K anytime transport.
//! - `build_v4_weiner_runspace`: Run-Space Weiner-Tree Transport (Theorem 3) + ramp fill.
//! - `build_v5_band_native`: Unified Band-Native Selective Transport (Lead #4, zero `4n` base).

#![forbid(unsafe_code)]

use crate::{
    install_guarded_sentinels, CompactSeg, LRun, OnlineUnified16, Slot16, MAX_ONLINE_DICT,
    MAX_UNIFIED_N, ROW_MASK_20,
};
use std::collections::BinaryHeap;

const MAX_SHORTCUTS_ONLINE: usize = MAX_ONLINE_DICT - 256; // 1792

/// Reusable constructor scratch buffers (zero per-block reallocations after warmup;
/// exact peak scratch tracked honestly).
pub struct BuildScratch {
    pub d1: Vec<u32>,
    pub d2: Vec<u32>,
    pub d3: Vec<u32>,
    pub f_byte: Vec<u8>,
    pub lut2: Vec<u16>,             // 256 * 256 = 65536 entries (128 KiB)
    pub digram_lo: Vec<u32>,        // 256 * 256 (256 KiB)
    pub digram_hi: Vec<u32>,        // 256 * 256 (256 KiB)
    pub cands_u64: Vec<u64>,        // reusable candidate sorting buffer
    pub runs: Vec<LRun>,            // reusable L-run buffer
    pub segs_cur: Vec<CompactSeg>,  // Weiner run-space current level segments
    pub segs_all: Vec<CompactSeg>,  // Weiner archived candidate segments
    pub last_peak_scratch: usize,   // tracked peak scratch bytes for last build
    pub last_dict_shortcuts: usize, // number of multi-byte shortcuts installed
    pub last_bailed_guard: bool,    // whether cheap entropy gate fell back to depth-1
}

impl Default for BuildScratch {
    fn default() -> Self {
        Self {
            d1: Vec::new(),
            d2: Vec::new(),
            d3: Vec::new(),
            f_byte: Vec::new(),
            lut2: vec![0u16; 65536],
            digram_lo: vec![0u32; 65536],
            digram_hi: vec![0u32; 65536],
            cands_u64: Vec::with_capacity(65536),
            runs: Vec::new(),
            segs_cur: Vec::new(),
            segs_all: Vec::new(),
            last_peak_scratch: 0,
            last_dict_shortcuts: 0,
            last_bailed_guard: false,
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
fn init_literal_dict(dict: &mut Vec<Slot16>) {
    dict.clear();
    for c in 0..256usize {
        let mut bytes = [0u8; 15];
        bytes[0] = c as u8;
        dict.push(Slot16 { bytes, len: 1 });
    }
}

#[inline(always)]
fn byte_at_f(row: usize, starts: &[u32; 256], counts: &[u32; 256]) -> u8 {
    // O(log 256) = 8 steps, used ONLY for the <= 240 sentinel guard steps!
    let r = row as u32;
    let mut lo = 0usize;
    let mut hi = 256usize;
    while lo + 1 < hi {
        let mid = (lo + hi) >> 1;
        if starts[mid] <= r {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    // Skip zero-count buckets if `starts[lo] == r` and `counts[lo] == 0`
    while lo < 255 && counts[lo] == 0 {
        lo += 1;
    }
    lo as u8
}

/// Matched online `4n` `FL` control (`ctrl_fl_online_4lane` / `ctrl_fl_1lane`):
/// ONE pass writing `base[bpos[c]++] = (c << 20) | y` + Theorem 7 bit-31 sentinel setup.
pub fn build_ctrl_fl_online(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);

    let mut bpos = starts;
    for (y, &b) in l.iter().enumerate() {
        let c = b as usize;
        let p = bpos[c] as usize;
        bpos[c] = (p + 1) as u32;
        rep.base[p] = ((c as u32) << 20) | (y as u32);
    }

    // For depth-1 `ctrl_fl`, every entry is ALREADY a 1-byte literal: `step_fl(r)` reads `base[r]`!
    // Save raw `base` lookups before writing STOP_BIT: since max_k = 1, we only need 1 step!
    let mut base_snap_fl = [0u32; 32];
    let _ = &mut base_snap_fl;
    // Actually `install_guarded_sentinels` calls `step_fl` BEFORE mutating `rep.base`!
    // Wait: `step_fl` borrows `rep.base`? We can pass a closure reading `base` via a tiny helper:
    // For max_k == 1, we only need `base[cur]` during phases 1-2 BEFORE phase 3 mutates `rep.base`.
    // Extract the `<= 16` steps directly here or build a lightweight helper!
    install_ctrl_fl_sentinels(rep, min_multilane_n);
}

fn install_ctrl_fl_sentinels(rep: &mut OnlineUnified16, min_multilane_n: usize) {
    let n = rep.n;
    rep.use_multilane = false;
    rep.prefix_len = 0;
    rep.prefix_period = 0;
    rep.num_starts = 0;
    if n < min_multilane_n || n <= 3 {
        return;
    }
    let mut kept_starts = [0usize; crate::NUM_ONLINE_LANES];
    let e0 = rep.base[rep.orig_ptr];
    rep.prefix_bytes[0] = (e0 >> 20) as u8;
    let s0 = (e0 & ROW_MASK_20) as usize;
    if s0 == rep.orig_ptr {
        rep.use_multilane = true;
        rep.prefix_len = 1;
        rep.prefix_period = 1;
        return;
    }
    rep.prefix_len = 1;
    kept_starts[0] = s0;
    let mut num_kept = 1usize;

    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..crate::NUM_ONLINE_LANES {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let c = (rep.base[r_j] & ROW_MASK_20) as usize;
        if !kept_starts[..num_kept].contains(&c) {
            kept_starts[num_kept] = c;
            num_kept += 1;
        }
    }
    for j in 0..num_kept {
        let s = kept_starts[j];
        rep.orig_entries[j] = rep.base[s];
    }
    for j in 0..num_kept {
        let s = kept_starts[j];
        rep.base[s] = crate::STOP_BIT | (j as u32);
    }
    rep.num_starts = num_kept;
    rep.use_multilane = true;
}

/// Variant 1 (`v1_adj2_direct`): Fused Direct Adjoint Depth-2 Constructor (Theorem 4 + 6 + 7).
/// - Pass 1: build `d1` (`FL`).
/// - Pass 2a: L1-hot per-bucket 2-gram count over `l` (1 byte/row sequential) + cheap entropy gate.
/// - Pass 2b: ONE direct-to-`base` sequential adjoint scatter writing 1- & 2-byte shortcuts!
pub fn build_v1_adj2_direct(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    tau: u32,
    scratch: &mut BuildScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    // Pass 1: standard `FL` into `scratch.d1`
    scratch.d1.resize(n, 0);
    {
        let mut bpos = starts;
        for (y, &b) in l.iter().enumerate() {
            let c = b as usize;
            let p = bpos[c] as usize;
            bpos[c] = (p + 1) as u32;
            scratch.d1[p] = y as u32;
        }
    }

    // Pass 2a: L1-hot 2-gram counts per F-bucket `c2` (1n sequential read of `l`)
    scratch.cands_u64.clear();
    for c2 in 0..256usize {
        let cnt2 = counts[c2];
        if cnt2 < tau {
            continue;
        }
        let lo = starts[c2] as usize;
        let hi = lo + cnt2 as usize;
        let mut c1_cnt = [0u32; 256];
        for &b in &l[lo..hi] {
            c1_cnt[b as usize] += 1;
        }
        for c1 in 0..256usize {
            let cnt = c1_cnt[c1];
            if cnt >= tau {
                // Pack: (cnt << 16) | (c2 << 8) | c1
                scratch
                    .cands_u64
                    .push((u64::from(cnt) << 16) | ((c2 as u64) << 8) | (c1 as u64));
            }
        }
    }

    // Select top `MAX_SHORTCUTS_ONLINE` (1792) digrams by count
    let keep = scratch.cands_u64.len().min(MAX_SHORTCUTS_ONLINE);
    if keep < scratch.cands_u64.len() {
        scratch
            .cands_u64
            .select_nth_unstable_by(keep, |a, b| b.cmp(a));
        scratch.cands_u64.truncate(keep);
    }

    // Cheap entropy guard: if top 1792 digrams cover < 25% of rows (e.g. uniform random),
    // skip Pass 2b and emit exact depth-1 `base` directly from `d1`!
    let covered: u64 = scratch.cands_u64.iter().map(|&v| v >> 16).sum();
    if keep == 0 || (n >= 4096 && covered * 4 < n as u64) {
        scratch.last_bailed_guard = true;
        for c in 0..256usize {
            let lo = starts[c] as usize;
            let hi = lo + counts[c] as usize;
            let tag = (c as u32) << 20;
            for x in lo..hi {
                rep.base[x] = tag | scratch.d1[x];
            }
        }
        scratch.last_peak_scratch = n * 4 + scratch.cands_u64.len() * 8;
        install_ctrl_fl_sentinels(rep, min_multilane_n);
        return;
    }

    // Populate `lut2` (for touched `c2` rows only) and `dict`
    let mut touched_c2 = [false; 256];
    for &packed in &scratch.cands_u64 {
        let c2 = ((packed >> 8) & 0xFF) as usize;
        if !touched_c2[c2] {
            touched_c2[c2] = true;
            let row = &mut scratch.lut2[c2 * 256..(c2 + 1) * 256];
            for c1 in 0..256 {
                row[c1] = c1 as u16;
            }
        }
    }
    for &packed in &scratch.cands_u64 {
        let c2 = ((packed >> 8) & 0xFF) as usize;
        let c1 = (packed & 0xFF) as usize;
        let wid = rep.dict.len() as u16;
        let mut bytes = [0u8; 15];
        bytes[0] = c1 as u8;
        bytes[1] = c2 as u8;
        rep.dict.push(Slot16 { bytes, len: 2 });
        scratch.lut2[c2 * 256 + c1] = wid;
    }
    scratch.last_dict_shortcuts = rep.dict.len() - 256;

    // Pass 2b: ONE sequential adjoint scatter directly into `rep.base`!
    let mut bpos = starts;
    let d1 = &scratch.d1;
    let lut2 = &scratch.lut2;
    let base = &mut rep.base;
    for c2 in 0..256usize {
        let cnt2 = counts[c2] as usize;
        if cnt2 == 0 {
            continue;
        }
        let lo = starts[c2] as usize;
        let hi = lo + cnt2;
        if touched_c2[c2] {
            let row_lut = &lut2[c2 * 256..(c2 + 1) * 256];
            for y in lo..hi {
                let c1 = l[y] as usize;
                let wid = u32::from(row_lut[c1]);
                let dst = if wid >= 256 { d1[y] } else { y as u32 };
                let p = bpos[c1] as usize;
                bpos[c1] = (p + 1) as u32;
                base[p] = (wid << 20) | dst;
            }
        } else {
            for y in lo..hi {
                let c1 = l[y] as usize;
                let p = bpos[c1] as usize;
                bpos[c1] = (p + 1) as u32;
                base[p] = ((c1 as u32) << 20) | (y as u32);
            }
        }
    }

    scratch.last_peak_scratch = n * 4 + 65536 * 2 + scratch.cands_u64.len() * 8;
    let d1_ref = &scratch.d1;
    install_guarded_sentinels(rep, 2, min_multilane_n, |row| {
        (byte_at_f(row, &starts, counts), d1_ref[row])
    });
}

/// Variant 2 (`v2_adj3_fused`): Layered Adjoint Depth-3 Fused Single-Pass Scatter (Theorem 4 + 6 + 7).
/// - Pass 1: build `d1` (`FL`).
/// - Pass 2: build `d2[LF(y)] = d1[y]` AND record exact digram interval bounds `[digram_lo, digram_hi)`.
/// - Pass 3a: L1-hot count of 3-grams inside digram intervals with width `>= tau_expand` + joint top-1792 selection.
/// - Pass 3b: ONE fused sequential scatter writing 1-, 2-, AND 3-byte shortcuts simultaneously into `base`!
pub fn build_v2_adj3_fused(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    tau: u32,
    tau_expand: u32,
    scratch: &mut BuildScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    // Pass 1: build `d1` (`FL`)
    scratch.d1.resize(n, 0);
    {
        let mut bpos = starts;
        for (y, &b) in l.iter().enumerate() {
            let c = b as usize;
            let p = bpos[c] as usize;
            bpos[c] = (p + 1) as u32;
            scratch.d1[p] = y as u32;
        }
    }

    // Pass 2: build `d2[LF(y)] = d1[y]` and record exact `[digram_lo[c2*256+c3], digram_hi[c2*256+c3])`!
    scratch.d2.resize(n, 0);
    let mut active_c3 = Vec::with_capacity(256);
    {
        let mut bpos = starts;
        let d1 = &scratch.d1;
        let d2 = &mut scratch.d2;
        let d_lo = &mut scratch.digram_lo;
        let d_hi = &mut scratch.digram_hi;
        for c3 in 0..256usize {
            let cnt3 = counts[c3] as usize;
            if cnt3 == 0 {
                continue;
            }
            active_c3.push(c3);
            let lo = starts[c3] as usize;
            let hi = lo + cnt3;
            let before = bpos;
            for y in lo..hi {
                let c2 = l[y] as usize;
                let p = bpos[c2] as usize;
                bpos[c2] = (p + 1) as u32;
                d2[p] = d1[y];
            }
            for c2 in 0..256usize {
                let idx = (c2 << 8) | c3;
                d_lo[idx] = before[c2];
                d_hi[idx] = bpos[c2];
            }
        }
    }

    // Pass 3a: collect all 2-grams (`cnt >= tau`) and 3-grams inside wide digrams (`width >= tau_expand`)!
    // Pack candidate into u64:
    //   bits 32..64: score (= cnt; both 2-gram and 3-gram marginal gain over previous level is `cnt`!)
    //   bit 24:      is_trigram (0 = 2-gram, 1 = 3-gram)
    //   bits 16..24: c3 (0 for 2-gram)
    //   bits 8..16:  c2
    //   bits 0..8:   c1
    scratch.cands_u64.clear();
    let mut digram_cov_top = 0u64;
    for c2 in 0..256usize {
        if counts[c2] < tau {
            continue;
        }
        for &c3 in &active_c3 {
            let idx = (c2 << 8) | c3;
            let lo = scratch.digram_lo[idx];
            let hi = scratch.digram_hi[idx];
            let w = hi - lo;
            if w >= tau {
                // 2-gram `(c2, c3)` has exact count `w`!
                scratch
                    .cands_u64
                    .push((u64::from(w) << 32) | ((c3 as u64) << 8) | (c2 as u64));
                digram_cov_top += u64::from(w);
            }
            if w >= tau_expand {
                let mut c1_cnt = [0u32; 256];
                for &b in &l[lo as usize..hi as usize] {
                    c1_cnt[b as usize] += 1;
                }
                for c1 in 0..256usize {
                    let cnt = c1_cnt[c1];
                    if cnt >= tau {
                        scratch.cands_u64.push(
                            (u64::from(cnt) << 32)
                                | (1u64 << 24)
                                | ((c3 as u64) << 16)
                                | ((c2 as u64) << 8)
                                | (c1 as u64),
                        );
                    }
                }
            }
        }
    }

    let keep = scratch.cands_u64.len().min(MAX_SHORTCUTS_ONLINE);
    if keep < scratch.cands_u64.len() {
        scratch
            .cands_u64
            .select_nth_unstable_by(keep, |a, b| b.cmp(a));
        scratch.cands_u64.truncate(keep);
    }

    // Cheap entropy guard
    if keep == 0 || (n >= 4096 && digram_cov_top * 4 < n as u64) {
        scratch.last_bailed_guard = true;
        for c in 0..256usize {
            let lo = starts[c] as usize;
            let hi = lo + counts[c] as usize;
            let tag = (c as u32) << 20;
            for x in lo..hi {
                rep.base[x] = tag | scratch.d1[x];
            }
        }
        scratch.last_peak_scratch = n * 8 + 65536 * 8 + scratch.cands_u64.len() * 8;
        install_ctrl_fl_sentinels(rep, min_multilane_n);
        return;
    }

    // Populate 2-gram `lut2[c2][c1]` and sparse 3-gram list grouped by `(c2, c3)`!
    let mut touched_c2 = [false; 256];
    let mut tri_entries: Vec<(u16, u8, u16)> = Vec::with_capacity(keep); // ((c2<<8)|c3, c1, wid)

    for &packed in &scratch.cands_u64 {
        let is_tri = (packed >> 24) & 1 != 0;
        let wid = rep.dict.len() as u16;
        if !is_tri {
            let c1 = (packed & 0xFF) as usize;
            let c2 = ((packed >> 8) & 0xFF) as usize;
            if !touched_c2[c2] {
                touched_c2[c2] = true;
                let row = &mut scratch.lut2[c2 * 256..(c2 + 1) * 256];
                for k in 0..256 {
                    row[k] = k as u16;
                }
            }
            let mut bytes = [0u8; 15];
            bytes[0] = c1 as u8;
            bytes[1] = c2 as u8;
            rep.dict.push(Slot16 { bytes, len: 2 });
            scratch.lut2[c2 * 256 + c1] = wid;
        } else {
            let c1 = (packed & 0xFF) as u8;
            let c2 = ((packed >> 8) & 0xFF) as u8;
            let c3 = ((packed >> 16) & 0xFF) as u8;
            let mut bytes = [0u8; 15];
            bytes[0] = c1;
            bytes[1] = c2;
            bytes[2] = c3;
            rep.dict.push(Slot16 { bytes, len: 3 });
            tri_entries.push((((c2 as u16) << 8) | (c3 as u16), c1, wid));
        }
    }
    scratch.last_dict_shortcuts = rep.dict.len() - 256;
    tri_entries.sort_unstable_by_key(|&(key, _, _)| key);

    // Pass 3b: ONE fused direct-to-`base` scatter for ALL 1-, 2-, and 3-grams simultaneously!
    const TRI_FLAG: u16 = 0x8000;
    let mut bpos = starts;
    let d1 = &scratch.d1;
    let d2 = &scratch.d2;
    let lut2 = &scratch.lut2;
    let d_lo = &scratch.digram_lo;
    let d_hi = &scratch.digram_hi;
    let base = &mut rep.base;
    let mut tri_idx = 0usize;
    let mut lut3 = [0u16; 256];

    for c2 in 0..256usize {
        if counts[c2] == 0 {
            continue;
        }
        let has_2g = touched_c2[c2];
        for &c3 in &active_c3 {
            let key = ((c2 as u16) << 8) | (c3 as u16);
            let lo = d_lo[key as usize] as usize;
            let hi = d_hi[key as usize] as usize;
            let tri_start = tri_idx;
            while tri_idx < tri_entries.len() && tri_entries[tri_idx].0 == key {
                tri_idx += 1;
            }
            if lo == hi {
                continue;
            }
            if tri_start < tri_idx {
                if has_2g {
                    lut3.copy_from_slice(&lut2[c2 * 256..(c2 + 1) * 256]);
                } else {
                    for k in 0..256 {
                        lut3[k] = k as u16;
                    }
                }
                for &(_, c1, wid) in &tri_entries[tri_start..tri_idx] {
                    lut3[c1 as usize] = wid | TRI_FLAG;
                }
                for y in lo..hi {
                    let c1 = l[y] as usize;
                    let entry = lut3[c1];
                    let wid = u32::from(entry & 0x0FFF);
                    let dst = if entry >= TRI_FLAG {
                        d2[y]
                    } else if wid >= 256 {
                        d1[y]
                    } else {
                        y as u32
                    };
                    let p = bpos[c1] as usize;
                    bpos[c1] = (p + 1) as u32;
                    base[p] = (wid << 20) | dst;
                }
            } else if has_2g {
                let row_lut = &lut2[c2 * 256..(c2 + 1) * 256];
                for y in lo..hi {
                    let c1 = l[y] as usize;
                    let wid = u32::from(row_lut[c1]);
                    let dst = if wid >= 256 { d1[y] } else { y as u32 };
                    let p = bpos[c1] as usize;
                    bpos[c1] = (p + 1) as u32;
                    base[p] = (wid << 20) | dst;
                }
            } else {
                for y in lo..hi {
                    let c1 = l[y] as usize;
                    let p = bpos[c1] as usize;
                    bpos[c1] = (p + 1) as u32;
                    base[p] = ((c1 as u32) << 20) | (y as u32);
                }
            }
        }
    }

    scratch.last_peak_scratch =
        n * 8 + 65536 * 10 + scratch.cands_u64.len() * 8 + tri_entries.len() * 6;
    let d1_ref = &scratch.d1;
    install_guarded_sentinels(rep, 3, min_multilane_n, |row| {
        (byte_at_f(row, &starts, counts), d1_ref[row])
    });
}

/// Variant 3 (`v3_adj4_layered`): Anytime Layered Adjoint Constructor up to `max_k` (`4` or `6`, Theorem 6).
/// Starts from fused depth-2 `base` and `d2`, then performs selective layered adjoint passes
/// over active intervals of width `>= tau_expand`, monotonically overwriting `base` whenever
/// a deeper word wins a slot (zero `assigned_len`, zero random `fl` chase!).
pub fn build_v3_adj4_layered(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    max_k: usize,
    tau: u32,
    tau_expand: u32,
    scratch: &mut BuildScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    assert!((3..=15).contains(&max_k));
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    // Pass 1: build `d1` (`FL`)
    scratch.d1.resize(n, 0);
    {
        let mut bpos = starts;
        for (y, &b) in l.iter().enumerate() {
            let c = b as usize;
            let p = bpos[c] as usize;
            bpos[c] = (p + 1) as u32;
            scratch.d1[p] = y as u32;
        }
    }

    // Pass 2: build `d2` AND initialize `base` with top digrams (budget reserve: e.g. half for 2-grams,
    // rest for deeper levels — or allocate dynamically per depth!).
    // First count 2-grams quickly from `l` to choose top `digram_budget` digrams and gate random blocks.
    let digram_budget = (MAX_SHORTCUTS_ONLINE * 45) / 100; // ~806 digram slots, leaving ~986 for k>=3!
    scratch.cands_u64.clear();
    for c2 in 0..256usize {
        let cnt2 = counts[c2];
        if cnt2 < tau {
            continue;
        }
        let lo = starts[c2] as usize;
        let hi = lo + cnt2 as usize;
        let mut c1_cnt = [0u32; 256];
        for &b in &l[lo..hi] {
            c1_cnt[b as usize] += 1;
        }
        for c1 in 0..256usize {
            let cnt = c1_cnt[c1];
            if cnt >= tau {
                scratch
                    .cands_u64
                    .push((u64::from(cnt) << 16) | ((c2 as u64) << 8) | (c1 as u64));
            }
        }
    }
    let keep2 = scratch.cands_u64.len().min(digram_budget);
    if keep2 < scratch.cands_u64.len() {
        scratch
            .cands_u64
            .select_nth_unstable_by(keep2, |a, b| b.cmp(a));
        scratch.cands_u64.truncate(keep2);
    }
    let covered2: u64 = scratch.cands_u64.iter().map(|&v| v >> 16).sum();
    if keep2 == 0 || (n >= 4096 && covered2 * 4 < n as u64) {
        scratch.last_bailed_guard = true;
        for c in 0..256usize {
            let lo = starts[c] as usize;
            let hi = lo + counts[c] as usize;
            let tag = (c as u32) << 20;
            for x in lo..hi {
                rep.base[x] = tag | scratch.d1[x];
            }
        }
        scratch.last_peak_scratch = n * 4 + scratch.cands_u64.len() * 8;
        install_ctrl_fl_sentinels(rep, min_multilane_n);
        return;
    }

    let mut touched_c2 = [false; 256];
    for &packed in &scratch.cands_u64 {
        let c2 = ((packed >> 8) & 0xFF) as usize;
        if !touched_c2[c2] {
            touched_c2[c2] = true;
            let row = &mut scratch.lut2[c2 * 256..(c2 + 1) * 256];
            for k in 0..256 {
                row[k] = k as u16;
            }
        }
    }
    for &packed in &scratch.cands_u64 {
        let c2 = ((packed >> 8) & 0xFF) as usize;
        let c1 = (packed & 0xFF) as usize;
        let wid = rep.dict.len() as u16;
        let mut bytes = [0u8; 15];
        bytes[0] = c1 as u8;
        bytes[1] = c2 as u8;
        rep.dict.push(Slot16 { bytes, len: 2 });
        scratch.lut2[c2 * 256 + c1] = wid;
    }

    // Pass 2 scatter: simultaneously fill `base` (valid depth-2 anytime state!) AND `d2` (for depth-3),
    // and collect active depth-2 intervals `I(c1 c2)` with width >= `tau_expand`!
    #[derive(Clone, Copy)]
    struct Interval {
        lo: u32,
        hi: u32,
        word: [u8; 15],
    }
    let mut b_ivs: Vec<Vec<Interval>> = vec![Vec::new(); 256];
    scratch.d2.resize(n, 0);
    {
        let mut bpos = starts;
        let d1 = &scratch.d1;
        let d2 = &mut scratch.d2;
        let lut2 = &scratch.lut2;
        let base = &mut rep.base;
        for c2 in 0..256usize {
            let cnt2 = counts[c2] as usize;
            if cnt2 == 0 {
                continue;
            }
            let lo = starts[c2] as usize;
            let hi = lo + cnt2;
            let before = bpos;
            if touched_c2[c2] {
                let row_lut = &lut2[c2 * 256..(c2 + 1) * 256];
                for y in lo..hi {
                    let c1 = l[y] as usize;
                    let wid = u32::from(row_lut[c1]);
                    let d = d1[y];
                    let dst = if wid >= 256 { d } else { y as u32 };
                    let p = bpos[c1] as usize;
                    bpos[c1] = (p + 1) as u32;
                    base[p] = (wid << 20) | dst;
                    d2[p] = d;
                }
            } else {
                for y in lo..hi {
                    let c1 = l[y] as usize;
                    let d = d1[y];
                    let p = bpos[c1] as usize;
                    bpos[c1] = (p + 1) as u32;
                    base[p] = ((c1 as u32) << 20) | (y as u32);
                    d2[p] = d;
                }
            }
            for c1 in 0..256usize {
                let w = bpos[c1] - before[c1];
                if w >= tau_expand {
                    let mut word = [0u8; 15];
                    word[0] = c1 as u8;
                    word[1] = c2 as u8;
                    b_ivs[c1].push(Interval {
                        lo: before[c1],
                        hi: bpos[c1],
                        word,
                    });
                }
            }
        }
    }

    let mut active_ivs: Vec<Interval> = Vec::new();
    for c in 0..256 {
        active_ivs.extend_from_slice(&b_ivs[c]);
        b_ivs[c].clear();
    }

    // Layered selective adjoint passes for depth = 3..=max_k!
    // Budget per remaining depth: divide remaining dict slots cleanly across `3..=max_k`.
    scratch.d3.resize(n, 0);
    let mut use_d2_as_src = true;

    for depth in 3..=max_k {
        let slots_left = MAX_ONLINE_DICT - rep.dict.len();
        if active_ivs.is_empty() || slots_left == 0 {
            break;
        }
        let levels_left = max_k - depth + 1;
        let level_budget = if levels_left == 1 {
            slots_left
        } else {
            (slots_left * 60 / 100).max(1)
        };

        // Step A: L1-hot count of child words `c * u` across active intervals (only scans `l` inside active!)
        // Pack: (cnt << 32) | (iv_idx << 8) | c
        scratch.cands_u64.clear();
        for (iv_idx, iv) in active_ivs.iter().enumerate() {
            let mut c_cnt = [0u32; 256];
            for &b in &l[iv.lo as usize..iv.hi as usize] {
                c_cnt[b as usize] += 1;
            }
            for c in 0..256usize {
                let cnt = c_cnt[c];
                if cnt >= tau {
                    scratch
                        .cands_u64
                        .push((u64::from(cnt) << 32) | ((iv_idx as u64) << 8) | (c as u64));
                }
            }
        }
        let keep = scratch.cands_u64.len().min(level_budget);
        if keep == 0 {
            break;
        }
        if keep < scratch.cands_u64.len() {
            scratch
                .cands_u64
                .select_nth_unstable_by(keep, |a, b| b.cmp(a));
            scratch.cands_u64.truncate(keep);
        }
        // Sort selected children by `(iv_idx, c)` so we can look them up in O(1) while sweeping `active_ivs`!
        scratch.cands_u64.sort_unstable_by_key(|&v| v & 0xFFFF_FFFF);

        // Assign dictionary IDs to selected children
        let mut sel_entries: Vec<(usize, u8, u16)> = Vec::with_capacity(keep);
        for &packed in &scratch.cands_u64 {
            let iv_idx = ((packed >> 8) & 0x00FF_FFFF) as usize;
            let c = (packed & 0xFF) as u8;
            let wid = rep.dict.len() as u16;
            let mut word = [0u8; 15];
            word[0] = c;
            word[1..depth].copy_from_slice(&active_ivs[iv_idx].word[..depth - 1]);
            rep.dict.push(Slot16 {
                bytes: word,
                len: depth as u8,
            });
            sel_entries.push((iv_idx, c, wid));
        }

        // Step B: ONE sequential sweep of `l` (skipping inactive gaps with 1-byte `bpos` advance,
        // scattering active intervals directly into `base` (Theorem 6 overwrite!) and `d_next` if `depth < max_k`)!
        let need_next = depth < max_k;
        let (d_src, d_dst): (&[u32], &mut [u32]) = if use_d2_as_src {
            (&scratch.d2, &mut scratch.d3)
        } else {
            (&scratch.d3, &mut scratch.d2)
        };
        let mut bpos = starts;
        let mut cur_y = 0usize;
        let mut sel_cursor = 0usize;
        let mut sel_lut = [0u16; 256];
        let base = &mut rep.base;

        for (iv_idx, iv) in active_ivs.iter().enumerate() {
            let lo = iv.lo as usize;
            let hi = iv.hi as usize;
            // Advance `bpos` across inactive gap `cur_y..lo` (1-byte `l` scan only!)
            for &b in &l[cur_y..lo] {
                bpos[b as usize] += 1;
            }
            cur_y = hi;

            let s0 = sel_cursor;
            while sel_cursor < sel_entries.len() && sel_entries[sel_cursor].0 == iv_idx {
                sel_cursor += 1;
            }
            let has_sel = s0 < sel_cursor;
            if !has_sel && !need_next {
                for &b in &l[lo..hi] {
                    bpos[b as usize] += 1;
                }
                continue;
            }
            if has_sel {
                sel_lut.fill(0);
                for &(_, c, wid) in &sel_entries[s0..sel_cursor] {
                    sel_lut[c as usize] = wid;
                }
            }
            let before = bpos;
            if need_next {
                if has_sel {
                    for y in lo..hi {
                        let c = l[y] as usize;
                        let p = bpos[c] as usize;
                        bpos[c] = (p + 1) as u32;
                        let dst = d_src[y];
                        d_dst[p] = dst;
                        let wid = sel_lut[c];
                        if wid != 0 {
                            base[p] = (u32::from(wid) << 20) | dst;
                        }
                    }
                } else {
                    for y in lo..hi {
                        let c = l[y] as usize;
                        let p = bpos[c] as usize;
                        bpos[c] = (p + 1) as u32;
                        d_dst[p] = d_src[y];
                    }
                }
                for c in 0..256usize {
                    let w = bpos[c] - before[c];
                    if w >= tau_expand {
                        let mut nw = [0u8; 15];
                        nw[0] = c as u8;
                        nw[1..depth].copy_from_slice(&iv.word[..depth - 1]);
                        b_ivs[c].push(Interval {
                            lo: before[c],
                            hi: bpos[c],
                            word: nw,
                        });
                    }
                }
            } else {
                // Final depth: no `d_dst` write needed! Only overwrite `base` for selected `c`!
                for y in lo..hi {
                    let c = l[y] as usize;
                    let p = bpos[c] as usize;
                    bpos[c] = (p + 1) as u32;
                    let wid = sel_lut[c];
                    if wid != 0 {
                        base[p] = (u32::from(wid) << 20) | d_src[y];
                    }
                }
            }
        }

        active_ivs.clear();
        if need_next {
            for c in 0..256 {
                active_ivs.extend_from_slice(&b_ivs[c]);
                b_ivs[c].clear();
            }
            use_d2_as_src = !use_d2_as_src;
        }
    }

    scratch.last_dict_shortcuts = rep.dict.len() - 256;
    scratch.last_peak_scratch = n * 12 + 65536 * 2 + scratch.cands_u64.len() * 8;
    let d1_ref = &scratch.d1;
    install_guarded_sentinels(rep, max_k, min_multilane_n, |row| {
        (byte_at_f(row, &starts, counts), d1_ref[row])
    });
}

/// Variant 4 (`v4_weiner_runspace`): Run-Space Weiner-Tree Transport (Theorem 3 + 6 + 7).
/// Builds exact maximal affine segments `S(w)` purely in run-space (`O(m(u) + r(I(u)))`,
/// ZERO row-wise scatter during discovery/transport!), selects top `1792` words, initializes
/// `base` via depth-1 linear ramps, and fills selected words with certified linear ramps!
pub fn build_v4_weiner_runspace(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    max_k: usize,
    tau: u32,
    scratch: &mut BuildScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);
    scratch.last_bailed_guard = false;
    scratch.last_dict_shortcuts = 0;

    // Step 1: Extract maximal L-runs in one sequential scan over `l`
    scratch.runs.clear();
    {
        let mut bpos = starts;
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let len = (j - i) as u32;
            let v_lo = bpos[b as usize];
            bpos[b as usize] += len;
            scratch.runs.push(LRun {
                u_lo: i as u32,
                len,
                v_lo,
                byte: b,
            });
            i = j;
        }
    }
    let runs = &scratch.runs;

    // Step 2: Initialize `base` from depth-1 runs as linear ramps!
    // Also save depth-1 `F`-bands? We don't even need `d1`! Wait: `base` starts as depth-1 `FL`!
    for &r in runs {
        let tag = u32::from(r.byte) << 20;
        let s0 = r.v_lo as usize;
        let d0 = r.u_lo;
        for j in 0..r.len as usize {
            rep.base[s0 + j] = tag | (d0 + j as u32);
        }
    }

    // Step 3: Run-space pruned Weiner-tree induction (Theorem 3) up to `max_k`!
    #[derive(Clone)]
    struct ActiveWord {
        lo: u32,
        len_occ: u32,
        word: [u8; 15],
        word_len: u8,
        seg_start: u32,
        seg_cnt: u32,
    }
    struct Cand {
        lo: u32,
        len_occ: u32,
        word: [u8; 15],
        word_len: u8,
        seg_start: u32,
        seg_cnt: u32,
    }

    let mut cur_words: Vec<ActiveWord> = Vec::with_capacity(256);
    scratch.segs_cur.clear();
    scratch.segs_all.clear();

    let mut r_by_byte: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    for &r in runs {
        r_by_byte[r.byte as usize].push(CompactSeg {
            dst_lo: r.u_lo,
            len: r.len,
        });
    }
    for c in 0..256usize {
        let cnt = counts[c];
        if cnt >= tau {
            let ss = scratch.segs_cur.len() as u32;
            let sc = r_by_byte[c].len() as u32;
            scratch.segs_cur.extend_from_slice(&r_by_byte[c]);
            let mut word = [0u8; 15];
            word[0] = c as u8;
            cur_words.push(ActiveWord {
                lo: starts[c],
                len_occ: cnt,
                word,
                word_len: 1,
                seg_start: ss,
                seg_cnt: sc,
            });
        }
    }

    let mut cands: Vec<Cand> = Vec::new();
    let mut b_words: Vec<Vec<ActiveWord>> = vec![Vec::new(); 256];
    let mut b_segs: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut child_src_lo = [0u32; 256];
    let mut child_len = [0u32; 256];
    let mut child_seg_start = [0u32; 256];
    let mut child_seg_cnt = [0u32; 256];
    let mut peak_weiner_bytes = runs.len() * std::mem::size_of::<LRun>();

    for depth in 2..=max_k {
        if cur_words.is_empty() {
            break;
        }
        for c in 0..256 {
            b_words[c].clear();
            b_segs[c].clear();
        }
        let mut r_idx = 0usize;
        for aw in &cur_words {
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
                let s = scratch.segs_cur[s_i];
                let s_hi = cur_s_lo + s.len;
                let r = runs[ri];
                let r_hi = r.u_lo + r.len;
                let x_end = s_hi.min(r_hi).min(i_hi);
                let piece_len = x_end - x;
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

        let b_segs_bytes: usize = b_segs.iter().map(|v| v.len() * 8).sum();
        cur_words.clear();
        scratch.segs_cur.clear();
        for c in 0..256 {
            for aw in &b_words[c] {
                let slice = &b_segs[c][aw.seg_start as usize..(aw.seg_start + aw.seg_cnt) as usize];
                let new_ss = scratch.segs_cur.len() as u32;
                scratch.segs_cur.extend_from_slice(slice);
                let all_ss = scratch.segs_all.len() as u32;
                scratch.segs_all.extend_from_slice(slice);
                cands.push(Cand {
                    lo: aw.lo,
                    len_occ: aw.len_occ,
                    word: aw.word,
                    word_len: aw.word_len,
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
        let cur_mem = runs.len() * std::mem::size_of::<LRun>()
            + b_segs_bytes
            + scratch.segs_cur.len() * 8
            + scratch.segs_all.len() * 8
            + cands.len() * std::mem::size_of::<Cand>();
        peak_weiner_bytes = peak_weiner_bytes.max(cur_mem);
    }

    // Step 4: Fast selection (top `MAX_SHORTCUTS_ONLINE` by gain = occ * (len - 1))
    // Sort selected shortcuts by ASCENDING `word_len` so Theorem 6 monotone overwrite works
    // WITHOUT any `assigned_len` array!!
    scratch.cands_u64.clear();
    for (idx, c) in cands.iter().enumerate() {
        let gain = u64::from(c.len_occ) * u64::from(c.word_len - 1);
        scratch.cands_u64.push((gain << 32) | (idx as u64));
    }
    let keep = scratch.cands_u64.len().min(MAX_SHORTCUTS_ONLINE);
    if keep < scratch.cands_u64.len() {
        scratch
            .cands_u64
            .select_nth_unstable_by(keep, |a, b| b.cmp(a));
        scratch.cands_u64.truncate(keep);
    }
    // Sort kept candidates by ascending `word_len` -> longer words overwrite shorter words cleanly!
    scratch
        .cands_u64
        .sort_unstable_by_key(|&v| cands[(v & 0xFFFF_FFFF) as usize].word_len);

    // Collect guard chains while `rep.base` is still pure depth-1 FL (zero `d1` array needed!).

    // Collect guard chains while `rep.base` is still pure depth-1 FL!
    let mut guard_chains: Vec<(usize, Vec<(usize, u32)>)> = Vec::new();
    let mut prefix_bytes = [0u8; 16];
    let mut prefix_len = 0usize;
    let mut prefix_period = 0usize;
    let do_ml = n >= min_multilane_n && max_k > 0 && n > max_k + 2;
    if do_ml {
        let mut cur = orig_ptr;
        let mut tail0 = Vec::with_capacity(max_k);
        for t in 0..max_k {
            let e = rep.base[cur];
            prefix_bytes[t] = (e >> 20) as u8;
            tail0.push((cur, e));
            cur = (e & ROW_MASK_20) as usize;
            if cur == orig_ptr {
                prefix_len = t + 1;
                prefix_period = t + 1;
                break;
            }
        }
        if prefix_period == 0 {
            prefix_len = max_k;
            guard_chains.push((cur, tail0));
            let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
            for _ in 1..crate::NUM_ONLINE_LANES {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let mut c = (rng as usize) % n;
                let mut tail = Vec::with_capacity(max_k);
                for _ in 0..max_k {
                    let e = rep.base[c];
                    tail.push((c, e));
                    c = (e & ROW_MASK_20) as usize;
                }
                if !guard_chains.iter().any(|&(s, _)| s == c) {
                    guard_chains.push((c, tail));
                }
            }
        }
    }

    // Apply certified affine linear ramps into `rep.base` in ascending `word_len` order!
    let base = &mut rep.base;
    for &packed in &scratch.cands_u64 {
        let c = &cands[(packed & 0xFFFF_FFFF) as usize];
        let wid = rep.dict.len() as u32;
        rep.dict.push(Slot16 {
            bytes: c.word,
            len: c.word_len,
        });
        let tag = wid << 20;
        let segs = &scratch.segs_all[c.seg_start as usize..(c.seg_start + c.seg_cnt) as usize];
        let mut src = c.lo as usize;
        for &seg in segs {
            let slen = seg.len as usize;
            let dst = seg.dst_lo;
            for j in 0..slen {
                base[src + j] = tag | (dst + j as u32);
            }
            src += slen;
        }
    }
    scratch.last_dict_shortcuts = rep.dict.len() - 256;
    scratch.last_peak_scratch = peak_weiner_bytes;

    // Install precomputed Theorem 7 sentinels!
    rep.use_multilane = false;
    rep.prefix_len = 0;
    rep.prefix_period = 0;
    rep.num_starts = 0;
    if do_ml {
        rep.use_multilane = true;
        rep.prefix_bytes = prefix_bytes;
        rep.prefix_len = prefix_len;
        rep.prefix_period = prefix_period;
        if prefix_period == 0 {
            for (_, tail) in &guard_chains {
                for &(row, lit_entry) in tail {
                    rep.base[row] = lit_entry;
                }
            }
            for (j, &(s, _)) in guard_chains.iter().enumerate() {
                rep.orig_entries[j] = rep.base[s];
            }
            for (j, &(s, _)) in guard_chains.iter().enumerate() {
                rep.base[s] = crate::STOP_BIT | (j as u32);
            }
            rep.num_starts = guard_chains.len();
        }
    }
}

/// Variant 5 (`v5_band_native`): Unified Band-Native Selective Transport (Lead #4 Falsifier).
/// Materialises ONLY certified affine bands `(src_lo, dst_lo, wid)` tiling `[0, n)` with ZERO `4n`
/// `base` array, plus a shift-6 uniform directory (`4 * (n / 64)` bytes) for O(1)-bucket lookup!
#[derive(Clone, Copy, Debug, Default)]
pub struct BandEntry {
    pub src_lo: u32,
    pub dst_lo: u32,
    pub wid: u16,
}

#[derive(Default)]
pub struct BandNativeMap {
    pub n: usize,
    pub orig_ptr: usize,
    pub bands: Vec<BandEntry>, // sentinel entry at end with `src_lo = n`
    pub dir: Vec<u32>,         // shift-6 directory: dir[x >> 6] = first band covering (x & !63)
    pub dict: Vec<Slot16>,
    pub visits_last: u64,
}

impl BandNativeMap {
    pub fn persistent_bytes(&self) -> usize {
        self.bands.len() * std::mem::size_of::<BandEntry>()
            + self.dir.len() * 4
            + self.dict.len() * std::mem::size_of::<Slot16>()
    }
}

pub fn build_v5_band_native(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    max_k: usize,
    tau: u32,
    scratch: &mut BuildScratch,
    out_map: &mut BandNativeMap,
) {
    let n = l.len();
    let starts = prefix_starts(counts);
    out_map.n = n;
    out_map.orig_ptr = orig_ptr;
    out_map.bands.clear();
    out_map.dir.clear();
    init_literal_dict(&mut out_map.dict);

    if n == 0 {
        return;
    }

    // Step 1: Extract maximal L-runs and build depth-1 F-bands sorted by `v_lo`
    scratch.runs.clear();
    {
        let mut bpos = starts;
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let len = (j - i) as u32;
            let v_lo = bpos[b as usize];
            bpos[b as usize] += len;
            scratch.runs.push(LRun {
                u_lo: i as u32,
                len,
                v_lo,
                byte: b,
            });
            i = j;
        }
    }
    let runs = &scratch.runs;

    // Group depth-1 F-bands by byte (automatically sorted by `v_lo`!)
    let mut d1_bands: Vec<BandEntry> = Vec::with_capacity(runs.len() + 1);
    {
        let mut by_b: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 256];
        for &r in runs {
            by_b[r.byte as usize].push((r.v_lo, r.u_lo));
        }
        for c in 0..256usize {
            for &(v_lo, u_lo) in &by_b[c] {
                d1_bands.push(BandEntry {
                    src_lo: v_lo,
                    dst_lo: u_lo,
                    wid: c as u16,
                });
            }
        }
        d1_bands.push(BandEntry {
            src_lo: n as u32,
            dst_lo: 0,
            wid: 0,
        });
    }

    // Step 2: Run-space pruned Weiner-tree induction up to `max_k`
    #[derive(Clone)]
    struct ActiveWord {
        lo: u32,
        len_occ: u32,
        word: [u8; 15],
        word_len: u8,
        seg_start: u32,
        seg_cnt: u32,
    }
    struct Cand {
        lo: u32,
        len_occ: u32,
        word: [u8; 15],
        word_len: u8,
        seg_start: u32,
        seg_cnt: u32,
    }

    let mut cur_words: Vec<ActiveWord> = Vec::with_capacity(256);
    scratch.segs_cur.clear();
    scratch.segs_all.clear();
    let mut r_by_byte: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    for &r in runs {
        r_by_byte[r.byte as usize].push(CompactSeg {
            dst_lo: r.u_lo,
            len: r.len,
        });
    }
    for c in 0..256usize {
        if counts[c] >= tau {
            let ss = scratch.segs_cur.len() as u32;
            let sc = r_by_byte[c].len() as u32;
            scratch.segs_cur.extend_from_slice(&r_by_byte[c]);
            let mut word = [0u8; 15];
            word[0] = c as u8;
            cur_words.push(ActiveWord {
                lo: starts[c],
                len_occ: counts[c],
                word,
                word_len: 1,
                seg_start: ss,
                seg_cnt: sc,
            });
        }
    }

    let mut cands: Vec<Cand> = Vec::new();
    let mut b_words: Vec<Vec<ActiveWord>> = vec![Vec::new(); 256];
    let mut b_segs: Vec<Vec<CompactSeg>> = vec![Vec::new(); 256];
    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut child_src_lo = [0u32; 256];
    let mut child_len = [0u32; 256];
    let mut child_seg_start = [0u32; 256];
    let mut child_seg_cnt = [0u32; 256];

    for depth in 2..=max_k {
        if cur_words.is_empty() {
            break;
        }
        for c in 0..256 {
            b_words[c].clear();
            b_segs[c].clear();
        }
        let mut r_idx = 0usize;
        for aw in &cur_words {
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
                let s = scratch.segs_cur[s_i];
                let s_hi = cur_s_lo + s.len;
                let r = runs[ri];
                let r_hi = r.u_lo + r.len;
                let x_end = s_hi.min(r_hi).min(i_hi);
                let piece_len = x_end - x;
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
        scratch.segs_cur.clear();
        for c in 0..256 {
            for aw in &b_words[c] {
                let slice = &b_segs[c][aw.seg_start as usize..(aw.seg_start + aw.seg_cnt) as usize];
                let new_ss = scratch.segs_cur.len() as u32;
                scratch.segs_cur.extend_from_slice(slice);
                let all_ss = scratch.segs_all.len() as u32;
                scratch.segs_all.extend_from_slice(slice);
                cands.push(Cand {
                    lo: aw.lo,
                    len_occ: aw.len_occ,
                    word: aw.word,
                    word_len: aw.word_len,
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
    }

    // Step 3: Select top `MAX_SHORTCUTS_ONLINE` words by gain, then laminar-sweep overlay onto `d1_bands`!
    scratch.cands_u64.clear();
    for (idx, c) in cands.iter().enumerate() {
        let gain = u64::from(c.len_occ) * u64::from(c.word_len - 1);
        scratch.cands_u64.push((gain << 32) | (idx as u64));
    }
    let keep = scratch.cands_u64.len().min(MAX_SHORTCUTS_ONLINE);
    if keep < scratch.cands_u64.len() {
        scratch
            .cands_u64
            .select_nth_unstable_by(keep, |a, b| b.cmp(a));
        scratch.cands_u64.truncate(keep);
    }

    struct SelWord {
        lo: u32,
        hi: u32,
        word_len: u8,
        wid: u16,
        seg_start: u32,
        seg_cnt: u32,
    }
    let mut sel: Vec<SelWord> = Vec::with_capacity(keep);
    for &packed in &scratch.cands_u64 {
        let c = &cands[(packed & 0xFFFF_FFFF) as usize];
        let wid = out_map.dict.len() as u16;
        out_map.dict.push(Slot16 {
            bytes: c.word,
            len: c.word_len,
        });
        sel.push(SelWord {
            lo: c.lo,
            hi: c.lo + c.len_occ,
            word_len: c.word_len,
            wid,
            seg_start: c.seg_start,
            seg_cnt: c.seg_cnt,
        });
    }
    // Laminar order: sort by `(lo ASC, hi DESC, word_len ASC)` so outer/shorter intervals come BEFORE inner/longer!
    sel.sort_unstable_by(|a, b| {
        a.lo.cmp(&b.lo)
            .then_with(|| b.hi.cmp(&a.hi))
            .then_with(|| a.word_len.cmp(&b.word_len))
    });

    // Laminar sweep: maintain stack of active selected words covering `x`!
    struct StackItem {
        hi: u32,
        wid: u16,
        seg_idx: usize,
        seg_end: usize,
        seg_src_lo: u32,
    }
    let mut stack: Vec<StackItem> = Vec::with_capacity(16);
    let mut sel_i = 0usize;
    let mut d1_i = 0usize;
    let mut x = 0u32;
    let n_u32 = n as u32;

    while x < n_u32 {
        // Pop expired stack items
        while let Some(top) = stack.last() {
            if top.hi <= x {
                stack.pop();
            } else {
                break;
            }
        }
        // Push all selected words starting at `x`
        while sel_i < sel.len() && sel[sel_i].lo == x {
            let sw = &sel[sel_i];
            stack.push(StackItem {
                hi: sw.hi,
                wid: sw.wid,
                seg_idx: sw.seg_start as usize,
                seg_end: (sw.seg_start + sw.seg_cnt) as usize,
                seg_src_lo: sw.lo,
            });
            sel_i += 1;
        }
        let next_start = if sel_i < sel.len() {
            sel[sel_i].lo
        } else {
            n_u32
        };

        if let Some(top) = stack.last_mut() {
            // Advance `top.seg_idx` until segment covers `x`
            while top.seg_idx < top.seg_end {
                let s = scratch.segs_all[top.seg_idx];
                if top.seg_src_lo + s.len <= x {
                    top.seg_src_lo += s.len;
                    top.seg_idx += 1;
                } else {
                    break;
                }
            }
            let s = scratch.segs_all[top.seg_idx];
            let seg_hi = top.seg_src_lo + s.len;
            let x_end = seg_hi.min(top.hi).min(next_start);
            out_map.bands.push(BandEntry {
                src_lo: x,
                dst_lo: s.dst_lo + (x - top.seg_src_lo),
                wid: top.wid,
            });
            x = x_end;
        } else {
            // Uncovered by any selected word -> emit depth-1 F-band piece!
            while d1_bands[d1_i + 1].src_lo <= x {
                d1_i += 1;
            }
            let b = d1_bands[d1_i];
            let b_hi = d1_bands[d1_i + 1].src_lo;
            let x_end = b_hi.min(next_start);
            out_map.bands.push(BandEntry {
                src_lo: x,
                dst_lo: b.dst_lo + (x - b.src_lo),
                wid: b.wid,
            });
            x = x_end;
        }
    }
    // Sentinel band at `n`
    out_map.bands.push(BandEntry {
        src_lo: n_u32,
        dst_lo: 0,
        wid: 0,
    });

    // Step 4: Build shift-6 uniform directory (`dir[x >> 6]`)
    let num_cells = (n + 63) >> 6;
    out_map.dir.resize(num_cells + 1, 0);
    let mut bi = 0usize;
    let num_bands = out_map.bands.len() - 1;
    for cell in 0..=num_cells {
        let target = (cell << 6) as u32;
        while bi + 1 < num_bands && out_map.bands[bi + 1].src_lo <= target {
            bi += 1;
        }
        out_map.dir[cell] = bi as u32;
    }

    scratch.last_dict_shortcuts = out_map.dict.len() - 256;
    scratch.last_peak_scratch = runs.len() * std::mem::size_of::<LRun>()
        + d1_bands.len() * std::mem::size_of::<BandEntry>()
        + scratch.segs_all.len() * 8
        + cands.len() * std::mem::size_of::<Cand>();
}

/// Shift-6 uniform-directory consumer for `v5_band_native` (zero `4n` table!).
#[inline(never)]
pub fn consume_v5_band_native(map: &BandNativeMap, out: &mut Vec<u8>) -> u64 {
    let n = map.n;
    out.resize(n + 16, 0);
    let bands = &map.bands;
    let dir = &map.dir;
    let dict = &map.dict;
    let mut x = map.orig_ptr as u32;
    let mut p = 0usize;
    let mut visits = 0u64;
    while p < n {
        let mut bi = dir[(x >> 6) as usize] as usize;
        while bands[bi + 1].src_lo <= x {
            bi += 1;
        }
        let b = bands[bi];
        let slot = &dict[b.wid as usize];
        out[p..p + 15].copy_from_slice(&slot.bytes);
        p += slot.len as usize;
        x = b.dst_lo + (x - b.src_lo);
        visits += 1;
    }
    out.truncate(n);
    visits
}

/// Reference `#2257` FL-chasing constructor (`select_unified_shortcuts`, `S-BWT`, `D=2048`),
/// reproduced faithfully from PR #2257 for exact matched constructor-speed comparison!
pub fn build_ref_2257_bwt(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    max_len: usize,
    tau: usize,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    init_literal_dict(&mut rep.dict);

    // Build `fl` and `f_byte`
    let mut fl = vec![0u32; n];
    let mut bpos = starts;
    for (y, &b) in l.iter().enumerate() {
        let c = b as usize;
        let p = bpos[c] as usize;
        bpos[c] = (p + 1) as u32;
        fl[p] = y as u32;
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256usize {
        let lo = starts[c] as usize;
        let hi = lo + counts[c] as usize;
        f_byte[lo..hi].fill(c as u8);
    }

    // Exact #2257 `enumerate_bwt_candidates_exact`
    let mut cur: Vec<u32> = fl.clone();
    let mut active: Vec<(usize, usize, usize)> = Vec::new();
    for c in 0..256 {
        if counts[c] as usize >= tau {
            let s = starts[c] as usize;
            active.push((s, s + counts[c] as usize, 1));
        }
    }
    let mut keep_spans: Vec<(usize, usize, usize)> = Vec::new();
    let mut next_active: Vec<(usize, usize, usize)> = Vec::new();
    for depth in 2..=max_len {
        next_active.clear();
        for &(lo, hi, prev_len) in &active {
            let mut dominated = false;
            let mut x = lo;
            while x < hi {
                let c = f_byte[cur[x] as usize];
                let mut y = x + 1;
                while y < hi && f_byte[cur[y] as usize] == c {
                    y += 1;
                }
                let w = y - x;
                if w >= tau {
                    if x == lo && y == hi {
                        dominated = true;
                    }
                    for slot in &mut cur[x..y] {
                        *slot = fl[*slot as usize];
                    }
                    next_active.push((x, y, depth));
                }
                x = y;
            }
            if prev_len >= 2 && !dominated {
                keep_spans.push((lo, hi, prev_len));
            }
        }
        std::mem::swap(&mut active, &mut next_active);
        if active.is_empty() {
            break;
        }
    }
    for &(lo, hi, len) in &active {
        if len >= 2 {
            keep_spans.push((lo, hi, len));
        }
    }

    // Exact #2257 `SelectorKind::BwtInterval` lazy greedy + per-row `fl` chasing!
    rep.base.resize(n, 0);
    for i in 0..n {
        rep.base[i] = (u32::from(f_byte[i]) << 20) | fl[i];
    }
    let mut assigned_len = vec![1u8; n];
    let mut heap: BinaryHeap<(usize, usize, usize)> = BinaryHeap::with_capacity(keep_spans.len());
    for (idx, &(lo, hi, len)) in keep_spans.iter().enumerate() {
        heap.push(((hi - lo) * (len - 1), len, idx));
    }
    while rep.dict.len() < MAX_ONLINE_DICT {
        let Some((est, _, idx)) = heap.pop() else {
            break;
        };
        if est == 0 {
            break;
        }
        let (lo, hi, len) = keep_spans[idx];
        let mut actual_gain = 0usize;
        let mut gaining_rows = 0usize;
        for &al in &assigned_len[lo..hi] {
            if len > al as usize {
                actual_gain += len - al as usize;
                gaining_rows += 1;
            }
        }
        if gaining_rows < tau {
            continue;
        }
        if actual_gain < est {
            heap.push((actual_gain, len, idx));
            continue;
        }
        let wid = rep.dict.len() as u32;
        let mut bytes = [0u8; 15];
        let mut y = lo;
        for b in &mut bytes[..len] {
            *b = f_byte[y];
            y = fl[y] as usize;
        }
        rep.dict.push(Slot16 {
            bytes,
            len: len as u8,
        });
        for x in lo..hi {
            if len > assigned_len[x] as usize {
                assigned_len[x] = len as u8;
                let mut z = x;
                for _ in 0..len {
                    z = fl[z] as usize;
                }
                rep.base[x] = (wid << 20) | (z as u32);
            }
        }
    }

    install_guarded_sentinels(rep, max_len, min_multilane_n, |row| (f_byte[row], fl[row]));
}

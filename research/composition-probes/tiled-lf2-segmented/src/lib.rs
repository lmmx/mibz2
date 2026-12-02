#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};

pub const MAX_UNIFIED_N: usize = 1 << 20;
pub const ROW_MASK_20: u32 = (1 << 20) - 1;
pub const STOP_BIT: u32 = 1 << 31;
pub const MAX_SEGS: usize = 64;
pub const SEGMENTS_DEFAULT: usize = 64;
pub const TILE_STEPS: usize = 128;
pub const REV_CHUNK: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeError {
    EmptyBlock,
    BlockTooLarge,
    InvalidOrigPtr,
    CountsMismatch,
    MalformedRle(ErrorKind),
}

pub fn validate_inputs(ll: &[u8], counts: &[u32; 256], orig_ptr: usize) -> Result<(), ProbeError> {
    let n = ll.len();
    if n == 0 {
        return Err(ProbeError::EmptyBlock);
    }
    if n >= MAX_UNIFIED_N {
        return Err(ProbeError::BlockTooLarge);
    }
    if orig_ptr >= n {
        return Err(ProbeError::InvalidOrigPtr);
    }
    let sum: usize = counts.iter().map(|&c| c as usize).sum();
    if sum != n {
        return Err(ProbeError::CountsMismatch);
    }
    Ok(())
}

/// Exact incremental streaming RLE1 expander + CRC-32/BZIP2 (`#![forbid(unsafe_code)]`).
///
/// Delegates clean interior stretches to `mibz2::rle::unrle` (AVX2 when available) using the
/// 3-step synchronizing suffix theorem: `rem[s-3] != rem[s-2] && rem[s-2] != rem[s-1]`
/// unconditionally guarantees `rem[..s]` does not end with an unfinished 4-byte run and leaves
/// exact state `(prev = rem[s-1], run = 1)`.
pub struct RleCrcStream {
    prev: u8,
    run: u8,
    crc_reg: u32,
    kernels: Kernels,
}

impl RleCrcStream {
    #[inline]
    pub fn new(kernels: Kernels) -> Self {
        Self {
            prev: 0,
            run: 0,
            crc_reg: !0u32,
            kernels,
        }
    }

    #[inline]
    fn feed_scalar(&mut self, bytes: &[u8], out: &mut Vec<u8>) {
        for &b in bytes {
            if self.run == 4 {
                if b > 0 {
                    out.resize(out.len() + b as usize, self.prev);
                }
                self.run = 0;
            } else if self.run > 0 && b == self.prev {
                out.push(b);
                self.run += 1;
            } else {
                out.push(b);
                self.prev = b;
                self.run = 1;
            }
        }
    }

    pub fn feed(&mut self, chunk: &[u8], out: &mut Vec<u8>) -> Result<(), ProbeError> {
        if chunk.is_empty() {
            return Ok(());
        }
        let out_start = out.len();
        let mut i = 0usize;
        if self.run > 0 {
            while i < chunk.len() {
                let b = chunk[i];
                if self.run == 4 {
                    if b > 0 {
                        out.resize(out.len() + b as usize, self.prev);
                    }
                    self.run = 0;
                    i += 1;
                    break;
                } else if b == self.prev {
                    out.push(b);
                    self.run += 1;
                    i += 1;
                } else {
                    self.run = 0;
                    break;
                }
            }
        }
        if i < chunk.len() {
            let rem = &chunk[i..];
            debug_assert_eq!(self.run, 0);
            if rem.len() >= 16 {
                let lo = rem.len().saturating_sub(64).max(3);
                let mut split = 0usize;
                let mut s = rem.len();
                while s >= lo {
                    if rem[s - 3] != rem[s - 2] && rem[s - 2] != rem[s - 1] {
                        split = s;
                        break;
                    }
                    s -= 1;
                }
                if split >= 3 {
                    rle::unrle(&rem[..split], out, self.kernels)
                        .map_err(ProbeError::MalformedRle)?;
                    self.prev = rem[split - 1];
                    self.run = 1;
                    if split < rem.len() {
                        self.feed_scalar(&rem[split..], out);
                    }
                } else {
                    self.feed_scalar(rem, out);
                }
            } else {
                self.feed_scalar(rem, out);
            }
        }
        if out.len() > out_start {
            self.crc_reg = crc::update_with(self.crc_reg, &out[out_start..], self.kernels);
        }
        Ok(())
    }

    #[inline]
    pub fn finish(self) -> Result<u32, ProbeError> {
        if self.run == 4 {
            return Err(ProbeError::MalformedRle(ErrorKind::RunUnfinished));
        }
        Ok(!self.crc_reg)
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
fn verify_bpos_matches_counts(bpos: &[u32; 256], counts: &[u32; 256]) -> Result<(), ProbeError> {
    let mut acc = 0u32;
    for c in 0..256 {
        acc += counts[c];
        if bpos[c] != acc {
            return Err(ProbeError::CountsMismatch);
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct BuildScratch {
    /// Length `n + 1`; slot `n` holds the L1-pinned cold sentinel `(H << 20)`.
    pub lf1: Vec<u32>,
    pub last_peak_scratch: usize,
    pub last_bailed_guard: bool,
    pub last_hot_cnt: usize,
    pub last_hot_coverage: f64,
    pub last_pass1_ns: u64,
    pub last_pass2_ns: u64,
}

pub struct RoomConsumerScratch {
    pub seg_bufs: Vec<Vec<u8>>,
    pub rev_buf: Vec<u8>,
    pub raw_buf: Vec<u8>,
    pub last_visits: usize,
    pub last_walk_ns: u64,
    pub last_rle_crc_ns: u64,
}

impl Default for RoomConsumerScratch {
    fn default() -> Self {
        let mut seg_bufs = Vec::with_capacity(MAX_SEGS);
        for _ in 0..MAX_SEGS {
            seg_bufs.push(Vec::with_capacity(64 * 1024));
        }
        Self {
            seg_bufs,
            rev_buf: vec![0u8; REV_CHUNK],
            raw_buf: Vec::new(),
            last_visits: 0,
            last_walk_ns: 0,
            last_rle_crc_ns: 0,
        }
    }
}

impl RoomConsumerScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.seg_bufs.iter().map(Vec::capacity).sum::<usize>()
            + self.rev_buf.capacity()
            + self.raw_buf.capacity()
    }
}

pub struct LfTable {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    /// Compact 4 B/slot branchless emitter for `k <= 2`:
    /// `len == 1`: `(1 << 16) | (c << 8)`
    /// `len == 2`: `(2 << 16) | (c1 << 8) | c2` (backward emit order: `c1`, then `c2`)
    pub dict_u32: Vec<u32>,
    pub is_k2: bool,
    pub use_multilane: bool,
    pub suffix_bytes: [u8; 4],
    pub suffix_len: usize,
    pub suffix_period: usize,
    pub num_starts: usize,
    pub starts: [u32; MAX_SEGS],
    pub orig_entries: [u32; MAX_SEGS],
}

impl Default for LfTable {
    fn default() -> Self {
        Self {
            n: 0,
            orig_ptr: 0,
            base: Vec::new(),
            dict_u32: Vec::with_capacity(2048),
            is_k2: false,
            use_multilane: false,
            suffix_bytes: [0u8; 4],
            suffix_len: 0,
            suffix_period: 0,
            num_starts: 0,
            starts: [0; MAX_SEGS],
            orig_entries: [0; MAX_SEGS],
        }
    }
}

impl LfTable {
    pub fn persistent_bytes(&self) -> usize {
        self.base.len() * 4
            + if self.is_k2 {
                self.dict_u32.len() * 4
            } else {
                0
            }
    }
}

#[inline(always)]
fn init_literal_dict_u32(dict_u32: &mut Vec<u32>) {
    dict_u32.clear();
    for c in 0..256u32 {
        dict_u32.push((1u32 << 16) | (c << 8));
    }
}

/// Predecessor-guarded bit-31 sentinel installation in backward-LF orientation.
///
/// Guarantees:
/// 1. For every kept start `s_j`, its `max_k` immediate backward predecessors are reverted to
///    1-byte literals so no depth-`<= max_k` shortcut can jump over a stop sentinel.
/// 2. No start `s_j` (`j >= 1`) lands on any of `orig_ptr`'s `max_k` predecessors (`kept_tails[0]`),
///    so the last segment in the cycle always holds at least `suffix_len` bytes on non-periodic
///    blocks.
fn install_lf_sentinels<F>(
    rep: &mut LfTable,
    max_k: usize,
    num_segs: usize,
    min_multilane_n: usize,
    mut step_lf: F,
) where
    F: FnMut(&[u32], usize) -> (u8, u32),
{
    let n = rep.n;
    rep.use_multilane = false;
    rep.suffix_len = 0;
    rep.suffix_period = 0;
    rep.num_starts = 0;
    if n < min_multilane_n || max_k == 0 || n <= max_k + 4 {
        return;
    }
    let want_segs = num_segs.min(MAX_SEGS);
    let mut kept_starts = [0u32; MAX_SEGS];
    let mut kept_tails = [[(0usize, 0u32); 4]; MAX_SEGS];

    let mut rev_buf = [0u8; 4];
    let mut cur = rep.orig_ptr;
    for t in 0..max_k {
        let (lb, nxt) = step_lf(&rep.base, cur);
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
    kept_starts[0] = cur as u32;
    let mut num_kept = 1usize;

    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..want_segs {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let mut c = r_j;
        let mut clashes_orig = false;
        for t in 0..max_k {
            let (lb, nxt) = step_lf(&rep.base, c);
            kept_tails[num_kept][t] = (c, (u32::from(lb) << 20) | nxt);
            c = nxt as usize;
        }
        let s = c as u32;
        for t in 0..max_k {
            if kept_tails[0][t].0 == c {
                clashes_orig = true;
                break;
            }
        }
        if !clashes_orig && !kept_starts[..num_kept].contains(&s) {
            kept_starts[num_kept] = s;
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
        let s = kept_starts[j] as usize;
        rep.starts[j] = kept_starts[j];
        rep.orig_entries[j] = rep.base[s];
    }
    for j in 0..num_kept {
        let s = kept_starts[j] as usize;
        rep.base[s] = STOP_BIT | (j as u32);
    }
    rep.num_starts = num_kept;
    rep.use_multilane = true;
}

/// Control C1 constructor: safe 8-byte run-skipping sequential `LF^1` build (`(c << 20) | nxt`).
pub fn build_lf1_safe(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_segs: usize,
    rep: &mut LfTable,
    scratch: &mut BuildScratch,
) -> Result<(), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let n = ll.len();
    let mut bpos = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.is_k2 = false;
    rep.base.resize(n, 0);
    scratch.last_bailed_guard = false;
    scratch.last_hot_cnt = 0;
    scratch.last_hot_coverage = 0.0;
    scratch.last_peak_scratch = 0;

    let base = &mut rep.base[..n];
    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes([
            ll[i],
            ll[i + 1],
            ll[i + 2],
            ll[i + 3],
            ll[i + 4],
            ll[i + 5],
            ll[i + 6],
            ll[i + 7],
        ]);
        if w == w.rotate_left(8) {
            let c = ll[i] as usize;
            let s = bpos[c];
            bpos[c] = s + 8;
            let b = ((c as u32) << 20) | s;
            base[i] = b;
            base[i + 1] = b + 1;
            base[i + 2] = b + 2;
            base[i + 3] = b + 3;
            base[i + 4] = b + 4;
            base[i + 5] = b + 5;
            base[i + 6] = b + 6;
            base[i + 7] = b + 7;
        } else {
            for k in 0..8 {
                let c = ll[i + k] as usize;
                let s = bpos[c];
                bpos[c] = s + 1;
                base[i + k] = ((c as u32) << 20) | s;
            }
        }
        i += 8;
    }
    while i < n {
        let c = ll[i] as usize;
        let s = bpos[c];
        bpos[c] = s + 1;
        base[i] = ((c as u32) << 20) | s;
        i += 1;
    }
    verify_bpos_matches_counts(&bpos, counts)?;
    install_lf_sentinels(rep, 1, num_segs, 64, |base, row| {
        let e = base[row];
        ((e >> 20) as u8, e & ROW_MASK_20)
    });
    Ok(())
}

#[inline]
fn select_hot_alphabet<const H: usize>(counts: &[u32; 256]) -> ([u8; H], [u8; 256], usize, u64) {
    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    for c in 0..256usize {
        order[c] = (counts[c], c as u8);
    }
    order.select_nth_unstable_by(H, |a, b| b.0.cmp(&a.0));
    let mut hot_bytes = [0u8; H];
    let mut rank = [H as u8; 256];
    let mut hot_cnt = 0usize;
    let mut hot_sum = 0u64;
    for &(cnt, b) in &order[..H] {
        if cnt == 0 {
            continue;
        }
        rank[b as usize] = hot_cnt as u8;
        hot_bytes[hot_cnt] = b;
        hot_cnt += 1;
        hot_sum += u64::from(cnt);
    }
    (hot_bytes, rank, hot_cnt, hot_sum)
}

#[inline]
fn populate_k2_dict<const H: usize>(dict_u32: &mut Vec<u32>, hot_bytes: &[u8; H], hot_cnt: usize) {
    init_literal_dict_u32(dict_u32);
    for &c1 in &hot_bytes[..hot_cnt] {
        let c1_sh = u32::from(c1) << 8;
        for &c2 in &hot_bytes[..hot_cnt] {
            dict_u32.push((2u32 << 16) | c1_sh | u32::from(c2));
        }
    }
}

/// Pass 1 shared by `v6b` and sentinel/tiled constructors: 8-byte run-skipping sequential fill
/// of `lf1[0..n]` storing `(rank[c] << 20) | nxt`, plus L1-pinned sentinel at `lf1[n]`.
fn fill_lf1_ranked(
    ll: &[u8],
    counts: &[u32; 256],
    rank: &[u8; 256],
    sentinel_rank: u32,
    lf1: &mut Vec<u32>,
) -> Result<(), ProbeError> {
    let n = ll.len();
    let mut bpos = prefix_starts(counts);
    lf1.resize(n + 1, 0);
    let dst = &mut lf1[..n];
    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes([
            ll[i],
            ll[i + 1],
            ll[i + 2],
            ll[i + 3],
            ll[i + 4],
            ll[i + 5],
            ll[i + 6],
            ll[i + 7],
        ]);
        if w == w.rotate_left(8) {
            let c = ll[i] as usize;
            let s = bpos[c];
            bpos[c] = s + 8;
            let b = (u32::from(rank[c]) << 20) | s;
            dst[i] = b;
            dst[i + 1] = b + 1;
            dst[i + 2] = b + 2;
            dst[i + 3] = b + 3;
            dst[i + 4] = b + 4;
            dst[i + 5] = b + 5;
            dst[i + 6] = b + 6;
            dst[i + 7] = b + 7;
        } else {
            for k in 0..8 {
                let c = ll[i + k] as usize;
                let s = bpos[c];
                bpos[c] = s + 1;
                dst[i + k] = (u32::from(rank[c]) << 20) | s;
            }
        }
        i += 8;
    }
    while i < n {
        let c = ll[i] as usize;
        let s = bpos[c];
        bpos[c] = s + 1;
        dst[i] = (u32::from(rank[c]) << 20) | s;
        i += 1;
    }
    verify_bpos_matches_counts(&bpos, counts)?;
    lf1[n] = sentinel_rank << 20;
    Ok(())
}

/// Control C2 constructor: faithful `transport-geometry` `v6b_lf2_runopt` branched Pass 2 (`H=42`).
pub fn build_v6b_branched(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_segs: usize,
    rep: &mut LfTable,
    scratch: &mut BuildScratch,
) -> Result<(), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let n = ll.len();
    let (hot_bytes, rank, hot_cnt, hot_sum) = select_hot_alphabet::<42>(counts);
    scratch.last_hot_cnt = hot_cnt;
    scratch.last_hot_coverage = (hot_sum as f64) / (n as f64);

    if n < 64 || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * 55) {
        build_lf1_safe(ll, counts, orig_ptr, num_segs, rep, scratch)?;
        scratch.last_bailed_guard = true;
        return Ok(());
    }

    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.is_k2 = true;
    rep.base.resize(n, 0);
    populate_k2_dict(&mut rep.dict_u32, &hot_bytes, hot_cnt);
    scratch.last_bailed_guard = false;

    fill_lf1_ranked(ll, counts, &rank, hot_cnt as u32, &mut scratch.lf1)?;

    let mut bpos = prefix_starts(counts);
    let lf1 = &scratch.lf1[..n];
    let base = &mut rep.base[..n];
    let stride = hot_cnt as u32;
    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes([
            ll[i],
            ll[i + 1],
            ll[i + 2],
            ll[i + 3],
            ll[i + 4],
            ll[i + 5],
            ll[i + 6],
            ll[i + 7],
        ]);
        if w == w.rotate_left(8) {
            let c1 = ll[i] as usize;
            let r1 = u32::from(rank[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 8;
            if r1 < stride {
                let pref = 256 + r1 * stride;
                let xs = x as usize;
                let lit_base = ((c1 as u32) << 20) | x;
                for k in 0..8 {
                    let e2 = lf1[xs + k];
                    let r2 = e2 >> 20;
                    if r2 < stride {
                        base[i + k] = ((pref + r2) << 20) | (e2 & ROW_MASK_20);
                    } else {
                        base[i + k] = lit_base + (k as u32);
                    }
                }
            } else {
                let b = ((c1 as u32) << 20) | x;
                for k in 0..8 {
                    base[i + k] = b + (k as u32);
                }
            }
        } else {
            for k in 0..8 {
                let c1 = ll[i + k] as usize;
                let r1 = u32::from(rank[c1]);
                let x = bpos[c1];
                bpos[c1] = x + 1;
                if r1 < stride {
                    let e2 = lf1[x as usize];
                    let r2 = e2 >> 20;
                    if r2 < stride {
                        let wid = 256 + r1 * stride + r2;
                        base[i + k] = (wid << 20) | (e2 & ROW_MASK_20);
                        continue;
                    }
                }
                base[i + k] = ((c1 as u32) << 20) | x;
            }
        }
        i += 8;
    }
    while i < n {
        let c1 = ll[i] as usize;
        let r1 = u32::from(rank[c1]);
        let x = bpos[c1];
        bpos[c1] = x + 1;
        if r1 < stride {
            let e2 = lf1[x as usize];
            let r2 = e2 >> 20;
            if r2 < stride {
                let wid = 256 + r1 * stride + r2;
                base[i] = (wid << 20) | (e2 & ROW_MASK_20);
                i += 1;
                continue;
            }
        }
        base[i] = ((c1 as u32) << 20) | x;
        i += 1;
    }
    scratch.last_peak_scratch = (n + 1) * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_segs, 64, |_, row| {
        (ll[row], lf1_ref[row] & ROW_MASK_20)
    });
    Ok(())
}

/// Branchless sentinel-guarded `Hot-H` backward-gather `LF^2` constructor (`#![forbid(unsafe_code)]`).
///
/// Uses L1-pinned sentinel `lf1[n] = (H << 20)` so cold bytes select `idx = n` via `cmov`
/// (touching ZERO cold bucket cache lines or TLB pages) and select `base[y]` via `cmov` with
/// zero data-dependent branches in the mixed dense loop.
pub fn build_sentinel_cmov<const H: usize>(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_segs: usize,
    rep: &mut LfTable,
    scratch: &mut BuildScratch,
) -> Result<(), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let n = ll.len();
    let (hot_bytes, rank, hot_cnt, hot_sum) = select_hot_alphabet::<H>(counts);
    scratch.last_hot_cnt = hot_cnt;
    scratch.last_hot_coverage = (hot_sum as f64) / (n as f64);

    // Entropy guard: bail before Pass 2 when top-H coverage is too low to pay back Pass 2.
    let min_cov_pct: u64 = if H <= 16 { 45 } else { 55 };
    if n < 64 || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * min_cov_pct) {
        build_lf1_safe(ll, counts, orig_ptr, num_segs, rep, scratch)?;
        scratch.last_bailed_guard = true;
        return Ok(());
    }

    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.is_k2 = true;
    rep.base.resize(n, 0);
    populate_k2_dict(&mut rep.dict_u32, &hot_bytes, hot_cnt);
    scratch.last_bailed_guard = false;

    let stride = hot_cnt as u32;
    fill_lf1_ranked(ll, counts, &rank, stride, &mut scratch.lf1)?;

    // Build pre-scaled lookup `r1_base[c] = 256 + rank[c] * stride` so Pass 2 avoids multiply!
    let mut r1_base = [0u32; 256];
    for c in 0..256 {
        r1_base[c] = 256 + u32::from(rank[c]) * stride;
    }

    let mut bpos = prefix_starts(counts);
    let lf1 = &scratch.lf1[..=n];
    let base = &mut rep.base[..n];
    let n_u32 = n as u32;
    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes([
            ll[i],
            ll[i + 1],
            ll[i + 2],
            ll[i + 3],
            ll[i + 4],
            ll[i + 5],
            ll[i + 6],
            ll[i + 7],
        ]);
        if w == w.rotate_left(8) {
            let c1 = ll[i] as usize;
            let r1 = u32::from(rank[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 8;
            if r1 < stride {
                let pref = r1_base[c1];
                let xs = x as usize;
                let lit_base = ((c1 as u32) << 20) | x;
                for k in 0..8 {
                    let e2 = lf1[xs + k];
                    let r2 = e2 >> 20;
                    let e_short = ((pref + r2) << 20) | (e2 & ROW_MASK_20);
                    let e_lit = lit_base + (k as u32);
                    base[i + k] = if r2 < stride { e_short } else { e_lit };
                }
            } else {
                let b = ((c1 as u32) << 20) | x;
                for k in 0..8 {
                    base[i + k] = b + (k as u32);
                }
            }
        } else {
            // Zero-branch sentinel-guarded 8-wide unrolled gather:
            // cold bytes redirect via cmov to L1-pinned `lf1[n] = (stride << 20)`.
            for k in 0..8 {
                let c1 = ll[i + k] as usize;
                let r1 = u32::from(rank[c1]);
                let x = bpos[c1];
                bpos[c1] = x + 1;
                let idx = if r1 < stride { x } else { n_u32 };
                let e2 = lf1[idx as usize];
                let r2 = e2 >> 20;
                let e_short = ((r1_base[c1] + r2) << 20) | (e2 & ROW_MASK_20);
                let e_lit = ((c1 as u32) << 20) | x;
                base[i + k] = if r2 < stride { e_short } else { e_lit };
            }
        }
        i += 8;
    }
    while i < n {
        let c1 = ll[i] as usize;
        let r1 = u32::from(rank[c1]);
        let x = bpos[c1];
        bpos[c1] = x + 1;
        let idx = if r1 < stride { x } else { n_u32 };
        let e2 = lf1[idx as usize];
        let r2 = e2 >> 20;
        let e_short = ((r1_base[c1] + r2) << 20) | (e2 & ROW_MASK_20);
        let e_lit = ((c1 as u32) << 20) | x;
        base[i] = if r2 < stride { e_short } else { e_lit };
        i += 1;
    }

    scratch.last_peak_scratch = (n + 1) * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_segs, 64, |_, row| {
        (ll[row], lf1_ref[row] & ROW_MASK_20)
    });
    Ok(())
}

/// 2-sweep L1/L2-streamer-bounded (`<= 16` active gather streams per sweep) sentinel `Hot-32`
/// constructor: Sweep A gathers ranks `0..16`, Sweep B patches ranks `16..32`.
pub fn build_tiled16_cmov(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_segs: usize,
    rep: &mut LfTable,
    scratch: &mut BuildScratch,
) -> Result<(), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let n = ll.len();
    const H: usize = 32;
    let (hot_bytes, rank, hot_cnt, hot_sum) = select_hot_alphabet::<H>(counts);
    scratch.last_hot_cnt = hot_cnt;
    scratch.last_hot_coverage = (hot_sum as f64) / (n as f64);

    if n < 64 || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * 55) {
        build_lf1_safe(ll, counts, orig_ptr, num_segs, rep, scratch)?;
        scratch.last_bailed_guard = true;
        return Ok(());
    }

    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.is_k2 = true;
    rep.base.resize(n, 0);
    populate_k2_dict(&mut rep.dict_u32, &hot_bytes, hot_cnt);
    scratch.last_bailed_guard = false;

    let stride = hot_cnt as u32;
    let half = 16u32.min(stride);
    fill_lf1_ranked(ll, counts, &rank, stride, &mut scratch.lf1)?;

    let mut r1_base = [0u32; 256];
    for c in 0..256 {
        r1_base[c] = 256 + u32::from(rank[c]) * stride;
    }

    let lf1 = &scratch.lf1[..=n];
    let base = &mut rep.base[..n];
    let n_u32 = n as u32;

    // Sweep A: at most 16 active gather streams (`r1 < 16`), writing every `base[y]`.
    {
        let mut bpos = prefix_starts(counts);
        for y in 0..n {
            let c1 = ll[y] as usize;
            let r1 = u32::from(rank[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 1;
            let idx = if r1 < half { x } else { n_u32 };
            let e2 = lf1[idx as usize];
            let r2 = e2 >> 20;
            let e_short = ((r1_base[c1] + r2) << 20) | (e2 & ROW_MASK_20);
            let e_lit = ((c1 as u32) << 20) | x;
            base[y] = if r2 < stride { e_short } else { e_lit };
        }
    }

    // Sweep B: second 16 streams (`16 <= r1 < stride`), patching only `r1 in [half, stride)`.
    if stride > half {
        let mut bpos = prefix_starts(counts);
        for y in 0..n {
            let c1 = ll[y] as usize;
            let r1 = u32::from(rank[c1]);
            let x = bpos[c1];
            bpos[c1] = x + 1;
            if r1 >= half && r1 < stride {
                let e2 = lf1[x as usize];
                let r2 = e2 >> 20;
                let e_short = ((r1_base[c1] + r2) << 20) | (e2 & ROW_MASK_20);
                let old = base[y];
                base[y] = if r2 < stride { e_short } else { old };
            }
        }
    }

    scratch.last_peak_scratch = (n + 1) * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_segs, 64, |_, row| {
        (ll[row], lf1_ref[row] & ROW_MASK_20)
    });
    Ok(())
}

/// V4 Rescue Constructor: Dependency-free Pass 2 (`build_sentinel_indep<H>`).
///
/// Key cross-stage insight from Stage 1 phase diagnosis:
/// Pass 1 already computed `(rank[c1] << 20) | x` into `lf1[y]`. Reading `e1 = lf1[y]`
/// sequentially in Pass 2 eliminates the `bpos[c1] += 1` store-forwarding dependency chain
/// completely, making every iteration `y` 100% data-independent so the CPU ROB can overlap
/// multiple `lf1[idx]` gather loads in parallel! Also removes the mispredicted dense run check
/// and uses power-of-2-padded `dict_u32` (`2048` entries) for bounds-check-free consumption.
pub fn build_sentinel_indep<const H: usize>(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    num_segs: usize,
    rep: &mut LfTable,
    scratch: &mut BuildScratch,
) -> Result<(), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let n = ll.len();
    let (hot_bytes, rank, hot_cnt, hot_sum) = select_hot_alphabet::<H>(counts);
    scratch.last_hot_cnt = hot_cnt;
    scratch.last_hot_coverage = (hot_sum as f64) / (n as f64);

    let min_cov_pct: u64 = if H <= 16 { 45 } else { 55 };
    if n < 64 || hot_cnt == 0 || (n >= 4096 && hot_sum * 100 < (n as u64) * min_cov_pct) {
        build_lf1_safe(ll, counts, orig_ptr, num_segs, rep, scratch)?;
        scratch.last_bailed_guard = true;
        return Ok(());
    }

    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.is_k2 = true;
    rep.base.resize(n, 0);
    populate_k2_dict(&mut rep.dict_u32, &hot_bytes, hot_cnt);
    // Pad `dict_u32` to 2048 entries so consumer `dict[wid & 2047]` is provably in-bounds.
    if rep.dict_u32.len() < 2048 {
        rep.dict_u32.resize(2048, 0);
    }
    scratch.last_bailed_guard = false;

    let stride = hot_cnt as u32;
    fill_lf1_ranked(ll, counts, &rank, stride, &mut scratch.lf1)?;

    // Precompute `r1_pref[r1] = 256 + r1 * stride` indexed directly by rank `0..=H`.
    let mut r1_pref = [0u32; 64];
    for r in 0..=hot_cnt.min(63) {
        r1_pref[r] = 256 + (r as u32) * stride;
    }

    let lf1 = &scratch.lf1[..=n];
    let base = &mut rep.base[..n];
    let n_u32 = n as u32;

    // 100% data-independent, zero-branch, 4-way unrolled gather loop:
    // no `bpos[c1]` RMW chain -> out-of-order engine overlaps 4-8 `lf1[idx]` loads concurrently.
    let mut i = 0usize;
    while i + 4 <= n {
        let e1_0 = lf1[i];
        let e1_1 = lf1[i + 1];
        let e1_2 = lf1[i + 2];
        let e1_3 = lf1[i + 3];

        let r1_0 = e1_0 >> 20;
        let r1_1 = e1_1 >> 20;
        let r1_2 = e1_2 >> 20;
        let r1_3 = e1_3 >> 20;

        let x0 = e1_0 & ROW_MASK_20;
        let x1 = e1_1 & ROW_MASK_20;
        let x2 = e1_2 & ROW_MASK_20;
        let x3 = e1_3 & ROW_MASK_20;

        let idx0 = if r1_0 < stride { x0 } else { n_u32 };
        let idx1 = if r1_1 < stride { x1 } else { n_u32 };
        let idx2 = if r1_2 < stride { x2 } else { n_u32 };
        let idx3 = if r1_3 < stride { x3 } else { n_u32 };

        let e2_0 = lf1[idx0 as usize];
        let e2_1 = lf1[idx1 as usize];
        let e2_2 = lf1[idx2 as usize];
        let e2_3 = lf1[idx3 as usize];

        let r2_0 = e2_0 >> 20;
        let r2_1 = e2_1 >> 20;
        let r2_2 = e2_2 >> 20;
        let r2_3 = e2_3 >> 20;

        let s0 = ((r1_pref[(r1_0 & 63) as usize] + r2_0) << 20) | (e2_0 & ROW_MASK_20);
        let s1 = ((r1_pref[(r1_1 & 63) as usize] + r2_1) << 20) | (e2_1 & ROW_MASK_20);
        let s2 = ((r1_pref[(r1_2 & 63) as usize] + r2_2) << 20) | (e2_2 & ROW_MASK_20);
        let s3 = ((r1_pref[(r1_3 & 63) as usize] + r2_3) << 20) | (e2_3 & ROW_MASK_20);

        let l0 = (u32::from(ll[i]) << 20) | x0;
        let l1 = (u32::from(ll[i + 1]) << 20) | x1;
        let l2 = (u32::from(ll[i + 2]) << 20) | x2;
        let l3 = (u32::from(ll[i + 3]) << 20) | x3;

        base[i] = if r2_0 < stride { s0 } else { l0 };
        base[i + 1] = if r2_1 < stride { s1 } else { l1 };
        base[i + 2] = if r2_2 < stride { s2 } else { l2 };
        base[i + 3] = if r2_3 < stride { s3 } else { l3 };
        i += 4;
    }
    while i < n {
        let e1 = lf1[i];
        let r1 = e1 >> 20;
        let x = e1 & ROW_MASK_20;
        let idx = if r1 < stride { x } else { n_u32 };
        let e2 = lf1[idx as usize];
        let r2 = e2 >> 20;
        let s = ((r1_pref[(r1 & 63) as usize] + r2) << 20) | (e2 & ROW_MASK_20);
        let l = (u32::from(ll[i]) << 20) | x;
        base[i] = if r2 < stride { s } else { l };
        i += 1;
    }

    scratch.last_peak_scratch = (n + 1) * 4;
    let lf1_ref = &scratch.lf1;
    install_lf_sentinels(rep, 2, num_segs, 64, |_, row| {
        (ll[row], lf1_ref[row] & ROW_MASK_20)
    });
    Ok(())
}

/// Reverse `src` in `REV_CHUNK` (`32 KiB`) L1d-hot slices and stream directly into `RleCrcStream`.
fn feed_reversed_to_rle_crc(
    src: &[u8],
    rev_buf: &mut [u8],
    stream: &mut RleCrcStream,
    out: &mut Vec<u8>,
) -> Result<(), ProbeError> {
    let mut rem = src.len();
    while rem > 0 {
        let take = rem.min(rev_buf.len());
        let start = rem - take;
        let slice = &src[start..rem];
        let dst = &mut rev_buf[..take];
        for (d, &b) in dst.iter_mut().zip(slice.iter().rev()) {
            *d = b;
        }
        stream.feed(dst, out)?;
        rem = start;
    }
    Ok(())
}

/// Stream completed backward segment buffers directly in forward order through `RleCrcStream`
/// without materialising a `900 KiB` pre-RLE1 assembly buffer on single-cycle blocks.
fn emit_segments_to_rle_crc(
    rep: &LfTable,
    seg_bufs: &[Vec<u8>],
    next_seg: &[usize],
    rev_buf: &mut [u8],
    raw_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    out.clear();
    let n = rep.n;
    let mut stream = RleCrcStream::new(kernels);

    // Follow the segment cycle starting from segment 0 (`kept_starts[0]`).
    let mut order = [0usize; MAX_SEGS];
    let mut order_len = 0usize;
    let mut total_bytes = 0usize;
    let mut cur = 0usize;
    loop {
        order[order_len] = cur;
        order_len += 1;
        total_bytes += seg_bufs[cur].len();
        let nxt = next_seg[cur];
        if nxt == 0 || order_len >= rep.num_starts {
            break;
        }
        cur = nxt;
    }

    if total_bytes == n && seg_bufs[order[order_len - 1]].len() >= rep.suffix_len {
        // Common single-cycle path: zero `900 KiB` assembly buffer!
        // Forward order = rev(last_seg[..len - suffix_len]), rev(prev_segs...), suffix_bytes.
        let last = order[order_len - 1];
        let last_trim = seg_bufs[last].len() - rep.suffix_len;
        if last_trim > 0 {
            feed_reversed_to_rle_crc(&seg_bufs[last][..last_trim], rev_buf, &mut stream, out)?;
        }
        for idx in (0..order_len - 1).rev() {
            let s = order[idx];
            feed_reversed_to_rle_crc(&seg_bufs[s], rev_buf, &mut stream, out)?;
        }
        if rep.suffix_len > 0 {
            stream.feed(&rep.suffix_bytes[..rep.suffix_len], out)?;
        }
        return stream.finish();
    }

    // Periodic / short-cycle fallback: reconstruct period `P` cleanly, rotate by `suffix_len`,
    // and repeat to `n` bytes.
    raw_buf.clear();
    raw_buf.reserve(total_bytes);
    for idx in (0..order_len).rev() {
        let s = order[idx];
        raw_buf.extend(seg_bufs[s].iter().rev().copied());
    }
    let p = raw_buf.len();
    debug_assert!(p > 0);
    // In `raw_buf` (which is `rev(B)`), the first `suffix_len % p` bytes are the suffix that
    // belongs at the end of each period.
    let rot = rep.suffix_len % p;
    if rot > 0 {
        raw_buf.rotate_left(rot);
    }
    let mut written = 0usize;
    while written < n {
        let take = (n - written).min(p);
        stream.feed(&raw_buf[..take], out)?;
        written += take;
    }
    stream.finish()
}

/// Fallback single-lane consumer for short/periodic blocks (`!rep.use_multilane` or `suffix_period > 0`).
fn consume_short_to_rle_crc(
    rep: &LfTable,
    scratch: &mut RoomConsumerScratch,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    out.clear();
    let n = rep.n;
    let mut stream = RleCrcStream::new(kernels);
    if rep.suffix_period > 0 {
        let p = rep.suffix_period;
        scratch.last_visits = p;
        let mut written = 0usize;
        while written < n {
            let take = (n - written).min(p);
            stream.feed(&rep.suffix_bytes[..take], out)?;
            written += take;
        }
        return stream.finish();
    }
    scratch.raw_buf.clear();
    let mut cur = rep.orig_ptr;
    let mut visits = 0usize;
    if rep.is_k2 {
        let dict = &rep.dict_u32;
        while scratch.raw_buf.len() < n {
            let e = rep.base[cur];
            let wid = (e >> 20) as usize;
            let d = dict[wid];
            let len = (d >> 16) as usize;
            scratch.raw_buf.push(((d >> 8) & 0xFF) as u8);
            if len == 2 && scratch.raw_buf.len() < n {
                scratch.raw_buf.push((d & 0xFF) as u8);
            }
            cur = (e & ROW_MASK_20) as usize;
            visits += 1;
            if cur == rep.orig_ptr {
                break;
            }
        }
    } else {
        loop {
            let e = rep.base[cur];
            scratch.raw_buf.push((e >> 20) as u8);
            cur = (e & ROW_MASK_20) as usize;
            visits += 1;
            if cur == rep.orig_ptr || scratch.raw_buf.len() == n {
                break;
            }
        }
    }
    scratch.raw_buf.reverse();
    let p = scratch.raw_buf.len();
    scratch.last_visits = visits;
    let mut written = 0usize;
    while written < n {
        let take = (n - written).min(p);
        stream.feed(&scratch.raw_buf[..take], out)?;
        written += take;
    }
    stream.finish()
}

/// Matched safe `L`-lane `TILE`-staged backward `LF^1` consumer + fused `RleCrcStream` (Control C1).
pub fn consume_lf1_room_fused<const L: usize>(
    rep: &LfTable,
    scratch: &mut RoomConsumerScratch,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    if !rep.use_multilane || rep.suffix_period > 0 {
        return consume_short_to_rle_crc(rep, scratch, out, kernels);
    }
    let ns = rep.num_starts;
    let base = &rep.base;
    let cap_hint = (2 * rep.n / ns.max(1)) + 64;
    if scratch.seg_bufs.len() < ns {
        scratch.seg_bufs.resize_with(ns, Vec::new);
    }
    for buf in &mut scratch.seg_bufs[..ns] {
        buf.clear();
        if buf.capacity() < cap_hint {
            buf.reserve(cap_hint - buf.len());
        }
    }
    let mut next_seg = [0usize; MAX_SEGS];
    let mut visits = 0usize;

    let mut rows = [0u32; L];
    let mut seg_of = [usize::MAX; L];
    let mut active = 0usize;
    let mut queued = 0usize;

    while active < L && queued < ns {
        let e = rep.orig_entries[queued];
        scratch.seg_bufs[queued].push((e >> 20) as u8);
        rows[active] = e & ROW_MASK_20;
        seg_of[active] = queued;
        visits += 1;
        queued += 1;
        active += 1;
    }

    let mut tile = [[0u8; TILE_STEPS]; L];
    while active == L {
        let mut st = [0usize; L];
        for j in 0..TILE_STEPS {
            let mut stopped = 0u64;
            for k in 0..L {
                let e = base[rows[k] as usize];
                if (e & STOP_BIT) != 0 {
                    stopped |= 1u64 << k;
                } else {
                    tile[k][j] = (e >> 20) as u8;
                    rows[k] = e & ROW_MASK_20;
                }
            }
            visits += L;
            if stopped != 0 {
                let mut m = stopped;
                while m != 0 {
                    let k = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let s = seg_of[k];
                    if j > st[k] {
                        scratch.seg_bufs[s].extend_from_slice(&tile[k][st[k]..j]);
                    }
                    let e = base[rows[k] as usize];
                    next_seg[s] = (e & !STOP_BIT) as usize;
                    visits -= 1; // stop check did not emit a step
                    if queued < ns {
                        let oe = rep.orig_entries[queued];
                        scratch.seg_bufs[queued].push((oe >> 20) as u8);
                        rows[k] = oe & ROW_MASK_20;
                        seg_of[k] = queued;
                        st[k] = j + 1;
                        visits += 1;
                        queued += 1;
                    } else {
                        seg_of[k] = usize::MAX;
                        active -= 1;
                    }
                }
                if active < L {
                    // Flush remaining active lanes up to `j + 1` and exit full-lane loop.
                    for k in 0..L {
                        let s = seg_of[k];
                        if s != usize::MAX && j + 1 > st[k] {
                            scratch.seg_bufs[s].extend_from_slice(&tile[k][st[k]..j + 1]);
                        }
                    }
                    break;
                }
            }
        }
        if active == L {
            for k in 0..L {
                let s = seg_of[k];
                if TILE_STEPS > st[k] {
                    scratch.seg_bufs[s].extend_from_slice(&tile[k][st[k]..TILE_STEPS]);
                }
            }
        }
    }

    // Drain remaining active lanes in parallel (compacted swap-remove, never 1-lane serial!).
    let mut live_rows = [0u32; L];
    let mut live_seg = [0usize; L];
    let mut live_len = 0usize;
    for k in 0..L {
        let s = seg_of[k];
        if s != usize::MAX {
            live_rows[live_len] = rows[k];
            live_seg[live_len] = s;
            live_len += 1;
        }
    }
    while live_len > 0 {
        let mut i = 0usize;
        while i < live_len {
            let e = base[live_rows[i] as usize];
            let s = live_seg[i];
            if (e & STOP_BIT) != 0 {
                next_seg[s] = (e & !STOP_BIT) as usize;
                live_len -= 1;
                live_rows[i] = live_rows[live_len];
                live_seg[i] = live_seg[live_len];
            } else {
                scratch.seg_bufs[s].push((e >> 20) as u8);
                live_rows[i] = e & ROW_MASK_20;
                visits += 1;
                i += 1;
            }
        }
    }

    scratch.last_visits = visits;
    emit_segments_to_rle_crc(
        rep,
        &scratch.seg_bufs,
        &next_seg,
        &mut scratch.rev_buf,
        &mut scratch.raw_buf,
        out,
        kernels,
    )
}

/// Safe `L`-lane `TILE`-staged backward `LF^2` consumer (`5-8 KiB` L1d `dict_u32`, zero inner
/// branches on 1-vs-2-byte emit) + fused `RleCrcStream`.
pub fn consume_lf2_room_fused<const L: usize>(
    rep: &LfTable,
    scratch: &mut RoomConsumerScratch,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    if !rep.is_k2 {
        return consume_lf1_room_fused::<L>(rep, scratch, out, kernels);
    }
    if !rep.use_multilane || rep.suffix_period > 0 {
        return consume_short_to_rle_crc(rep, scratch, out, kernels);
    }
    let ns = rep.num_starts;
    let base = &rep.base;
    let dict = &rep.dict_u32;
    let cap_hint = (2 * rep.n / ns.max(1)) + 64;
    if scratch.seg_bufs.len() < ns {
        scratch.seg_bufs.resize_with(ns, Vec::new);
    }
    for buf in &mut scratch.seg_bufs[..ns] {
        buf.clear();
        if buf.capacity() < cap_hint {
            buf.reserve(cap_hint - buf.len());
        }
    }
    let mut next_seg = [0usize; MAX_SEGS];
    let mut visits = 0usize;

    let mut rows = [0u32; L];
    let mut seg_of = [usize::MAX; L];
    let mut active = 0usize;
    let mut queued = 0usize;

    #[inline(always)]
    fn push_entry_k2(e: u32, dict: &[u32], buf: &mut Vec<u8>) -> u32 {
        let d = dict[(e >> 20) as usize];
        buf.push(((d >> 8) & 0xFF) as u8);
        if (d >> 16) == 2 {
            buf.push((d & 0xFF) as u8);
        }
        e & ROW_MASK_20
    }

    while active < L && queued < ns {
        let oe = rep.orig_entries[queued];
        rows[active] = push_entry_k2(oe, dict, &mut scratch.seg_bufs[queued]);
        seg_of[active] = queued;
        visits += 1;
        queued += 1;
        active += 1;
    }

    // Each lane's tile row holds up to `TILE_STEPS * 2 + 2` bytes (`258 B * 32 = 8.2 KiB` L1d).
    const TILE_BYTES: usize = TILE_STEPS * 2 + 2;
    let mut tile = [[0u8; TILE_BYTES]; L];
    let mut off = [0usize; L];

    while active == L {
        off.fill(0);
        for _ in 0..TILE_STEPS {
            let mut stopped = 0u64;
            for k in 0..L {
                let e = base[rows[k] as usize];
                if (e & STOP_BIT) != 0 {
                    stopped |= 1u64 << k;
                } else {
                    let d = dict[(e >> 20) as usize];
                    let p = off[k];
                    tile[k][p] = ((d >> 8) & 0xFF) as u8;
                    tile[k][p + 1] = (d & 0xFF) as u8;
                    off[k] = p + ((d >> 16) as usize);
                    rows[k] = e & ROW_MASK_20;
                }
            }
            visits += L;
            if stopped != 0 {
                let mut m = stopped;
                while m != 0 {
                    let k = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let s = seg_of[k];
                    if off[k] > 0 {
                        scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                        off[k] = 0;
                    }
                    let e = base[rows[k] as usize];
                    next_seg[s] = (e & !STOP_BIT) as usize;
                    visits -= 1;
                    if queued < ns {
                        let oe = rep.orig_entries[queued];
                        rows[k] = push_entry_k2(oe, dict, &mut scratch.seg_bufs[queued]);
                        seg_of[k] = queued;
                        visits += 1;
                        queued += 1;
                    } else {
                        seg_of[k] = usize::MAX;
                        active -= 1;
                    }
                }
                if active < L {
                    for k in 0..L {
                        let s = seg_of[k];
                        if s != usize::MAX && off[k] > 0 {
                            scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                            off[k] = 0;
                        }
                    }
                    break;
                }
            }
        }
        if active == L {
            for k in 0..L {
                let s = seg_of[k];
                if off[k] > 0 {
                    scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                }
            }
        }
    }

    // Drain remaining active lanes in parallel (compacted swap-remove, never 1-lane serial!).
    let mut live_rows = [0u32; L];
    let mut live_seg = [0usize; L];
    let mut live_len = 0usize;
    for k in 0..L {
        let s = seg_of[k];
        if s != usize::MAX {
            live_rows[live_len] = rows[k];
            live_seg[live_len] = s;
            live_len += 1;
        }
    }
    while live_len > 0 {
        let mut i = 0usize;
        while i < live_len {
            let e = base[live_rows[i] as usize];
            let s = live_seg[i];
            if (e & STOP_BIT) != 0 {
                next_seg[s] = (e & !STOP_BIT) as usize;
                live_len -= 1;
                live_rows[i] = live_rows[live_len];
                live_seg[i] = live_seg[live_len];
            } else {
                live_rows[i] = push_entry_k2(e, dict, &mut scratch.seg_bufs[s]);
                visits += 1;
                i += 1;
            }
        }
    }

    scratch.last_visits = visits;
    emit_segments_to_rle_crc(
        rep,
        &scratch.seg_bufs,
        &next_seg,
        &mut scratch.rev_buf,
        &mut scratch.raw_buf,
        out,
        kernels,
    )
}

/// V4 Rescue Consumer: bounds-check-eliminated `L`-lane (`8, 12, 16`) `LF^2` walk over
/// power-of-2 `dict[wid & 2047]` and `tile: [[u8; 258]; L]` (`q = off[k] & 255` -> `q + 1 < 258`,
/// zero inner bounds checks, zero inner 1-vs-2 branches), matching Haswell's 192-uop ROB.
pub fn consume_lf2_fast<const L: usize>(
    rep: &LfTable,
    scratch: &mut RoomConsumerScratch,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    if !rep.is_k2 {
        return consume_lf1_room_fused::<L>(rep, scratch, out, kernels);
    }
    if !rep.use_multilane || rep.suffix_period > 0 {
        return consume_short_to_rle_crc(rep, scratch, out, kernels);
    }
    assert!(rep.dict_u32.len() >= 2048);
    let dict: &[u32; 2048] = rep.dict_u32[..2048].try_into().unwrap();
    let ns = rep.num_starts;
    let base = &rep.base;
    let cap_hint = (2 * rep.n / ns.max(1)) + 64;
    if scratch.seg_bufs.len() < ns {
        scratch.seg_bufs.resize_with(ns, Vec::new);
    }
    for buf in &mut scratch.seg_bufs[..ns] {
        buf.clear();
        if buf.capacity() < cap_hint {
            buf.reserve(cap_hint - buf.len());
        }
    }
    let mut next_seg = [0usize; MAX_SEGS];
    let mut visits = 0usize;

    let mut rows = [0u32; L];
    let mut seg_of = [usize::MAX; L];
    let mut active = 0usize;
    let mut queued = 0usize;

    #[inline(always)]
    fn push_k2(e: u32, dict: &[u32; 2048], buf: &mut Vec<u8>) -> u32 {
        let d = dict[((e >> 20) as usize) & 2047];
        buf.push(((d >> 8) & 0xFF) as u8);
        if (d >> 16) == 2 {
            buf.push((d & 0xFF) as u8);
        }
        e & ROW_MASK_20
    }

    while active < L && queued < ns {
        let oe = rep.orig_entries[queued];
        rows[active] = push_k2(oe, dict, &mut scratch.seg_bufs[queued]);
        seg_of[active] = queued;
        visits += 1;
        queued += 1;
        active += 1;
    }

    // 127 steps * max 2 B/step = 254 B -> `q = off[k] & 255` implies `q + 1 <= 256 < 258`.
    const FAST_STEPS: usize = 127;
    let mut tile = [[0u8; 258]; L];
    let mut off = [0usize; L];

    while active == L {
        off.fill(0);
        for _ in 0..FAST_STEPS {
            let mut stopped = 0u64;
            for k in 0..L {
                let e = base[rows[k] as usize];
                if (e & STOP_BIT) != 0 {
                    stopped |= 1u64 << k;
                } else {
                    let d = dict[((e >> 20) as usize) & 2047];
                    let q = off[k] & 255;
                    let row_buf = &mut tile[k];
                    row_buf[q] = ((d >> 8) & 0xFF) as u8;
                    row_buf[q + 1] = (d & 0xFF) as u8;
                    off[k] = q + ((d >> 16) as usize);
                    rows[k] = e & ROW_MASK_20;
                }
            }
            visits += L;
            if stopped != 0 {
                let mut m = stopped;
                while m != 0 {
                    let k = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let s = seg_of[k];
                    if off[k] > 0 {
                        scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                        off[k] = 0;
                    }
                    let e = base[rows[k] as usize];
                    next_seg[s] = (e & !STOP_BIT) as usize;
                    visits -= 1;
                    if queued < ns {
                        let oe = rep.orig_entries[queued];
                        rows[k] = push_k2(oe, dict, &mut scratch.seg_bufs[queued]);
                        seg_of[k] = queued;
                        visits += 1;
                        queued += 1;
                    } else {
                        seg_of[k] = usize::MAX;
                        active -= 1;
                    }
                }
                if active < L {
                    for k in 0..L {
                        let s = seg_of[k];
                        if s != usize::MAX && off[k] > 0 {
                            scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                            off[k] = 0;
                        }
                    }
                    break;
                }
            }
        }
        if active == L {
            for k in 0..L {
                let s = seg_of[k];
                if off[k] > 0 {
                    scratch.seg_bufs[s].extend_from_slice(&tile[k][..off[k]]);
                }
            }
        }
    }

    let mut live_rows = [0u32; L];
    let mut live_seg = [0usize; L];
    let mut live_len = 0usize;
    for k in 0..L {
        let s = seg_of[k];
        if s != usize::MAX {
            live_rows[live_len] = rows[k];
            live_seg[live_len] = s;
            live_len += 1;
        }
    }
    while live_len > 0 {
        let mut i = 0usize;
        while i < live_len {
            let e = base[live_rows[i] as usize];
            let s = live_seg[i];
            if (e & STOP_BIT) != 0 {
                next_seg[s] = (e & !STOP_BIT) as usize;
                live_len -= 1;
                live_rows[i] = live_rows[live_len];
                live_seg[i] = live_seg[live_len];
            } else {
                live_rows[i] = push_k2(e, dict, &mut scratch.seg_bufs[s]);
                visits += 1;
                i += 1;
            }
        }
    }

    scratch.last_visits = visits;
    emit_segments_to_rle_crc(
        rep,
        &scratch.seg_bufs,
        &next_seg,
        &mut scratch.rev_buf,
        &mut scratch.raw_buf,
        out,
        kernels,
    )
}

/// Control C2 consumer: 8-lane direct-to-`seg_bufs` + separate `raw_buf` assembly + `unrle` + `crc32`
/// (faithful to `transport-geometry` `v6b_lf2_runopt_8lane`, plus paid `RLE1 + CRC32`).
pub fn consume_v6b_8lane_separate_rle_crc(
    rep: &LfTable,
    scratch: &mut RoomConsumerScratch,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    if !rep.is_k2 {
        return consume_lf1_room_fused::<8>(rep, scratch, out, kernels);
    }
    if !rep.use_multilane || rep.suffix_period > 0 {
        return consume_short_to_rle_crc(rep, scratch, out, kernels);
    }
    const L: usize = 8;
    let ns = rep.num_starts;
    let base = &rep.base;
    let dict = &rep.dict_u32;
    let cap_hint = (2 * rep.n / ns.max(1)) + 64;
    if scratch.seg_bufs.len() < ns {
        scratch.seg_bufs.resize_with(ns, Vec::new);
    }
    for buf in &mut scratch.seg_bufs[..ns] {
        buf.clear();
        if buf.capacity() < cap_hint {
            buf.reserve(cap_hint - buf.len());
        }
    }
    let mut next_seg = [0usize; MAX_SEGS];
    let mut visits = 0usize;

    let mut rows = [0u32; L];
    let mut seg_of = [usize::MAX; L];
    let mut active = 0usize;
    let mut queued = 0usize;
    while active < L && queued < ns {
        let oe = rep.orig_entries[queued];
        let d = dict[(oe >> 20) as usize];
        let b = &mut scratch.seg_bufs[queued];
        b.push(((d >> 8) & 0xFF) as u8);
        if (d >> 16) == 2 {
            b.push((d & 0xFF) as u8);
        }
        rows[active] = oe & ROW_MASK_20;
        seg_of[active] = queued;
        visits += 1;
        queued += 1;
        active += 1;
    }

    while active > 0 {
        for k in 0..L {
            let s = seg_of[k];
            if s == usize::MAX {
                continue;
            }
            let e = base[rows[k] as usize];
            if (e & STOP_BIT) != 0 {
                next_seg[s] = (e & !STOP_BIT) as usize;
                if queued < ns {
                    let oe = rep.orig_entries[queued];
                    let d = dict[(oe >> 20) as usize];
                    let b = &mut scratch.seg_bufs[queued];
                    b.push(((d >> 8) & 0xFF) as u8);
                    if (d >> 16) == 2 {
                        b.push((d & 0xFF) as u8);
                    }
                    rows[k] = oe & ROW_MASK_20;
                    seg_of[k] = queued;
                    visits += 1;
                    queued += 1;
                } else {
                    seg_of[k] = usize::MAX;
                    active -= 1;
                }
            } else {
                let d = dict[(e >> 20) as usize];
                let b = &mut scratch.seg_bufs[s];
                b.push(((d >> 8) & 0xFF) as u8);
                if (d >> 16) == 2 {
                    b.push((d & 0xFF) as u8);
                }
                rows[k] = e & ROW_MASK_20;
                visits += 1;
            }
        }
    }

    scratch.last_visits = visits;
    // Materialise full `900 KiB` pre-RLE1 `raw_buf` then run separate `unrle` + `crc32`.
    let n = rep.n;
    scratch.raw_buf.clear();
    scratch.raw_buf.reserve(n);
    let mut order = [0usize; MAX_SEGS];
    let mut order_len = 0usize;
    let mut cur = 0usize;
    loop {
        order[order_len] = cur;
        order_len += 1;
        let nxt = next_seg[cur];
        if nxt == 0 || order_len >= ns {
            break;
        }
        cur = nxt;
    }
    for idx in (0..order_len).rev() {
        let s = order[idx];
        scratch
            .raw_buf
            .extend(scratch.seg_bufs[s].iter().rev().copied());
    }
    let p = scratch.raw_buf.len();
    let rot = rep.suffix_len % p;
    if rot > 0 {
        scratch.raw_buf.rotate_left(rot);
    }
    if p < n {
        let mut full = Vec::with_capacity(n);
        while full.len() < n {
            let take = (n - full.len()).min(p);
            full.extend_from_slice(&scratch.raw_buf[..take]);
        }
        scratch.raw_buf = full;
    }
    out.clear();
    rle::unrle(&scratch.raw_buf[..n], out, kernels).map_err(ProbeError::MalformedRle)?;
    Ok(crc::crc32(out, kernels))
}

/// Control C0: Shipped production `mibz2::bwt::Segmented` + `mibz2::rle::unrle` + `mibz2::crc::crc32`.
pub fn run_ship_seg_rle_crc(
    seg: &mut Segmented,
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    raw_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    raw_buf.clear();
    seg.invert(ll, counts, orig_ptr as u32, raw_buf);
    out.clear();
    rle::unrle(raw_buf, out, kernels).map_err(ProbeError::MalformedRle)?;
    Ok(crc::crc32(out, kernels))
}

/// Reference oracle: plain `mibz2::bwt::walk` + `mibz2::rle::unrle` + `mibz2::crc::crc32`.
pub fn run_reference_oracle(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    kernels: Kernels,
) -> Result<(Vec<u8>, u32), ProbeError> {
    validate_inputs(ll, counts, orig_ptr)?;
    let mut tt = mibz2::bwt::TVector::new();
    mibz2::bwt::build(ll, counts, &mut tt);
    let mut raw = Vec::with_capacity(ll.len());
    mibz2::bwt::walk(&tt, orig_ptr as u32, &mut raw);
    let mut out = Vec::with_capacity(raw.len());
    rle::unrle(&raw, &mut out, kernels).map_err(ProbeError::MalformedRle)?;
    let c = crc::crc32(&out, kernels);
    Ok((out, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts_of(ll: &[u8]) -> [u32; 256] {
        let mut c = [0u32; 256];
        for &b in ll {
            c[b as usize] += 1;
        }
        c
    }

    fn verify_all_arms_on_block(ll: &[u8], orig_ptr: usize) {
        let counts = counts_of(ll);
        let kernels = Kernels::detect();
        let ref_res = run_reference_oracle(ll, &counts, orig_ptr, kernels);
        let mut seg = Segmented::default();
        let mut raw = Vec::new();
        let mut out = Vec::new();
        let mut rep = LfTable::default();
        let mut bscratch = BuildScratch::default();
        let mut cscratch = RoomConsumerScratch::default();

        let c0 = run_ship_seg_rle_crc(&mut seg, ll, &counts, orig_ptr, &mut raw, &mut out, kernels);
        match (&ref_res, &c0) {
            (Ok((ref_out, ref_crc)), Ok(crc0)) => {
                assert_eq!(*crc0, *ref_crc);
                assert_eq!(out, *ref_out);
            }
            (Err(e1), Err(e2)) => assert_eq!(e1, e2),
            _ => panic!("C0 mismatch vs oracle"),
        }

        // C1: LF1 32-lane fused
        build_lf1_safe(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch).unwrap();
        let c1 = consume_lf1_room_fused::<32>(&rep, &mut cscratch, &mut out, kernels);
        match (&ref_res, &c1) {
            (Ok((ref_out, ref_crc)), Ok(crc1)) => {
                assert_eq!(
                    *crc1,
                    *ref_crc,
                    "C1 crc mismatch n={} op={orig_ptr}",
                    ll.len()
                );
                assert_eq!(
                    out,
                    *ref_out,
                    "C1 bytes mismatch n={} op={orig_ptr}",
                    ll.len()
                );
            }
            (Err(e1), Err(e2)) => assert_eq!(e1, e2),
            _ => panic!("C1 error mismatch"),
        }

        // C2: v6b branched + 8-lane separate
        build_v6b_branched(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch).unwrap();
        let c2 = consume_v6b_8lane_separate_rle_crc(&rep, &mut cscratch, &mut out, kernels);
        match (&ref_res, &c2) {
            (Ok((ref_out, ref_crc)), Ok(crc2)) => {
                assert_eq!(*crc2, *ref_crc);
                assert_eq!(out, *ref_out);
            }
            (Err(e1), Err(e2)) => assert_eq!(e1, e2),
            _ => panic!("C2 error mismatch"),
        }

        // V1..V3: sentinel H in {16, 24, 32, 42} + L in {16, 32} + tiled16
        for mode in 0..5 {
            match mode {
                0 => build_sentinel_cmov::<16>(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch)
                    .unwrap(),
                1 => build_sentinel_cmov::<24>(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch)
                    .unwrap(),
                2 => build_sentinel_cmov::<32>(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch)
                    .unwrap(),
                3 => build_sentinel_cmov::<42>(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch)
                    .unwrap(),
                _ => {
                    build_tiled16_cmov(ll, &counts, orig_ptr, 32, &mut rep, &mut bscratch).unwrap()
                }
            }
            let r32 = consume_lf2_room_fused::<32>(&rep, &mut cscratch, &mut out, kernels);
            match (&ref_res, &r32) {
                (Ok((ref_out, ref_crc)), Ok(crc_got)) => {
                    assert_eq!(*crc_got, *ref_crc, "mode={mode} L=32 crc mismatch");
                    assert_eq!(out, *ref_out, "mode={mode} L=32 bytes mismatch");
                }
                (Err(e1), Err(e2)) => assert_eq!(e1, e2),
                _ => panic!("mode={mode} L=32 error mismatch"),
            }
            let r16 = consume_lf2_room_fused::<16>(&rep, &mut cscratch, &mut out, kernels);
            match (&ref_res, &r16) {
                (Ok((ref_out, ref_crc)), Ok(crc_got)) => {
                    assert_eq!(*crc_got, *ref_crc, "mode={mode} L=16 crc mismatch");
                    assert_eq!(out, *ref_out, "mode={mode} L=16 bytes mismatch");
                }
                (Err(e1), Err(e2)) => assert_eq!(e1, e2),
                _ => panic!("mode={mode} L=16 error mismatch"),
            }
        }

        // V4: dependency-free Pass 2 + bounds-check-free fast consumer (L = 8, 12, 16)
        build_sentinel_indep::<42>(ll, &counts, orig_ptr, 64, &mut rep, &mut bscratch).unwrap();
        for lanes in [8usize, 12, 16] {
            let rv4 = match lanes {
                8 => consume_lf2_fast::<8>(&rep, &mut cscratch, &mut out, kernels),
                12 => consume_lf2_fast::<12>(&rep, &mut cscratch, &mut out, kernels),
                _ => consume_lf2_fast::<16>(&rep, &mut cscratch, &mut out, kernels),
            };
            match (&ref_res, &rv4) {
                (Ok((ref_out, ref_crc)), Ok(crc_got)) => {
                    assert_eq!(*crc_got, *ref_crc, "V4 L={lanes} crc mismatch");
                    assert_eq!(out, *ref_out, "V4 L={lanes} bytes mismatch");
                }
                (Err(e1), Err(e2)) => assert_eq!(e1, e2),
                _ => panic!("V4 L={lanes} error mismatch"),
            }
        }
    }

    #[test]
    fn exhaustive_binary_all_orig_ptrs() {
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for op in 0..n {
                    verify_all_arms_on_block(&ll, op);
                }
            }
        }
    }

    #[test]
    fn seeded_multicycle_and_periodic_blocks() {
        let mut rng = 0x1234_5678_9ABC_DEF0u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for case in 0..300usize {
            let n = match case % 5 {
                0 => 2 + (next() as usize) % 30,
                1 => 64 + (next() as usize) % 192,
                2 => 100 + (next() as usize) % 200,
                3 => 300 + (next() as usize) % 500,
                _ => 65 + (next() as usize) % 64,
            };
            let alpha = match case % 4 {
                0 => 2usize,
                1 => 6,
                2 => 28,
                _ => 64,
            };
            let ll: Vec<u8> = if case % 7 == 0 {
                // Deliberately periodic / short-cycle column
                let p = 1 + (next() as usize) % 5;
                let pat: Vec<u8> = (0..p).map(|_| ((next() as usize) % alpha) as u8).collect();
                (0..n).map(|i| pat[i % p]).collect()
            } else {
                (0..n).map(|_| ((next() as usize) % alpha) as u8).collect()
            };
            let op = (next() as usize) % n;
            verify_all_arms_on_block(&ll, op);
        }
    }

    #[test]
    fn rle_crc_stream_boundary_adversarial() {
        let kernels = Kernels::detect();
        let mut cases: Vec<Vec<u8>> = vec![
            vec![],
            vec![7],
            vec![7, 7, 7],
            vec![7, 7, 7, 7],      // unfinished run -> Err
            vec![7, 7, 7, 7, 0],   // count = 0
            vec![7, 7, 7, 7, 1],   // count = 1
            vec![7, 7, 7, 7, 255], // max count
            vec![7, 7, 7, 7, 7],   // count byte equals run byte!
            vec![7, 7, 7, 7, 0, 7, 7, 7, 7, 2],
            vec![1, 2, 3, 4, 4, 4, 4, 3, 4, 4, 4, 4, 0, 5, 6],
            vec![9; 100],
            vec![9; 104], // 104 % 5 == 4 -> unfinished run!
        ];
        // Add random RLE streams with frequent 4-byte runs
        let mut rng = 0xCAFE_BABE_DEAD_BEEFu64;
        for _ in 0..80 {
            let len = 5 + ((rng % 200) as usize);
            let mut v = Vec::with_capacity(len);
            for _ in 0..len {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                if rng.is_multiple_of(5) {
                    let b = (rng & 3) as u8;
                    v.extend_from_slice(&[b, b, b, b, ((rng >> 8) % 12) as u8]);
                } else {
                    v.push((rng & 7) as u8);
                }
            }
            cases.push(v);
        }
        for raw in &cases {
            let mut ref_out = Vec::new();
            let ref_res =
                rle::unrle(raw, &mut ref_out, kernels).map(|()| crc::crc32(&ref_out, kernels));
            for split_sz in [1usize, 2, 3, 4, 5, 7, 16, 17, 32, 63, 1024] {
                let mut stream = RleCrcStream::new(kernels);
                let mut out = Vec::new();
                let mut got = Ok(0u32);
                for ch in raw.chunks(split_sz) {
                    if let Err(e) = stream.feed(ch, &mut out) {
                        got = Err(e);
                        break;
                    }
                }
                if got.is_ok() {
                    got = stream.finish();
                }
                match (&ref_res, &got) {
                    (Ok(rc), Ok(gc)) => {
                        assert_eq!(*gc, *rc, "crc mismatch split={split_sz}");
                        assert_eq!(out, ref_out, "bytes mismatch split={split_sz}");
                    }
                    (Err(e1), Err(ProbeError::MalformedRle(e2))) => assert_eq!(e1, e2),
                    _ => panic!("mismatch split={split_sz} ref={ref_res:?} got={got:?}"),
                }
            }
        }
    }

    #[test]
    fn malformed_inputs_rejected() {
        let mut rep = LfTable::default();
        let mut bs = BuildScratch::default();
        assert_eq!(
            build_sentinel_cmov::<32>(&[], &[0; 256], 0, 32, &mut rep, &mut bs),
            Err(ProbeError::EmptyBlock)
        );
        let mut counts = [0u32; 256];
        counts[b'a' as usize] = 4;
        assert_eq!(
            build_sentinel_cmov::<32>(b"aaaa", &counts, 4, 32, &mut rep, &mut bs),
            Err(ProbeError::InvalidOrigPtr)
        );
        counts[b'a' as usize] = 3;
        assert_eq!(
            build_sentinel_cmov::<32>(b"aaaa", &counts, 0, 32, &mut rep, &mut bs),
            Err(ProbeError::CountsMismatch)
        );
        counts[b'b' as usize] = 1; // sum==4 matches len, but bytes don't match!
        assert_eq!(
            build_sentinel_cmov::<32>(b"aaaa", &counts, 0, 32, &mut rep, &mut bs),
            Err(ProbeError::CountsMismatch)
        );
    }
}

//! Zero-sort O(M) run-space interval squaring, direct Nishimoto-Tabei move-pointer
//! navigation, predecessor-guarded multi-lane stitching, and width-gated adaptive squaring.
//!
//! Standalone research probe crate for `decoder-composition--move-pointer-band-squaring`.
//! `#![forbid(unsafe_code)]`; no external dependencies beyond `mibz2`.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

pub mod v2;

pub const MASK20: u64 = (1u64 << 20) - 1;
pub const STOP_BIT: u64 = 1u64 << 63;
pub const ADAPT_LONG_BIT: u64 = 1u64 << 60;
pub const MAX_SUPPORTED_N: usize = (1 << 20) - 1;
pub const SLAB_SIZE: usize = 32 * 1024;
pub const DEFAULT_ANCHORS: usize = 16;

/// Depth-1 base run-space map of LF (`r` maximal runs of L).
#[derive(Default)]
pub struct BaseRuns {
    pub n: usize,
    pub r: usize,
    /// Sorted source starts, length r + 1 (`src_start[r] == n`).
    pub src_start: Vec<u32>,
    /// Image starts `d_a = LF(src_start[a])`, length r.
    pub img_start: Vec<u32>,
    /// Byte value of each maximal run, length r.
    pub byte: Vec<u8>,
    /// Sorted image permutation: `img_start[pi[u]]` is strictly increasing, length r.
    pub pi: Vec<u32>,
    /// Sorted image start coordinates `img_start[pi[u]]` for O(log r) FL lookup, length r.
    pub sorted_img_start: Vec<u32>,
}

impl BaseRuns {
    pub fn allocated_bytes(&self) -> usize {
        self.src_start.capacity() * 4
            + self.img_start.capacity() * 4
            + self.byte.capacity()
            + self.pi.capacity() * 4
            + self.sorted_img_start.capacity() * 4
    }

    /// Build `BaseRuns` directly from raw byte column `L`.
    pub fn build_from_l(&mut self, l: &[u8]) {
        let n = l.len();
        self.n = n;
        self.src_start.clear();
        self.byte.clear();
        if n == 0 {
            self.r = 0;
            self.src_start.push(0);
            self.img_start.clear();
            self.pi.clear();
            self.sorted_img_start.clear();
            return;
        }

        let mut counts = [0u32; 256];
        let mut run_cnt = [0u32; 256];

        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let start = i;
            i += 1;
            while i < n && l[i] == b {
                i += 1;
            }
            let len = (i - start) as u32;
            self.src_start.push(start as u32);
            self.byte.push(b);
            counts[b as usize] += len;
            run_cnt[b as usize] += 1;
        }
        self.src_start.push(n as u32);
        self.finish_buckets(&counts, &run_cnt);
    }

    /// Build `BaseRuns` directly from `mibz2::runs::Runs::records()` (zero `ll` materialisation),
    /// coalescing consecutive records of the same byte (CAP=127 splits).
    pub fn build_from_records(&mut self, records: &[u16], n: usize) {
        self.n = n;
        self.src_start.clear();
        self.byte.clear();
        if n == 0 || records.is_empty() {
            self.r = 0;
            self.src_start.push(0);
            self.img_start.clear();
            self.pi.clear();
            self.sorted_img_start.clear();
            return;
        }

        let mut counts = [0u32; 256];
        let mut run_cnt = [0u32; 256];

        let mut pos = 0u32;
        let first = records[0];
        let mut cur_b = (first >> 8) as u8;
        let mut cur_len = (first & 0xFF) as u32;
        let mut cur_start = 0u32;
        pos += cur_len;

        for &rec in &records[1..] {
            let b = (rec >> 8) as u8;
            let len = (rec & 0xFF) as u32;
            if b == cur_b {
                cur_len += len;
            } else {
                self.src_start.push(cur_start);
                self.byte.push(cur_b);
                counts[cur_b as usize] += cur_len;
                run_cnt[cur_b as usize] += 1;
                cur_b = b;
                cur_start = pos;
                cur_len = len;
            }
            pos += len;
        }
        self.src_start.push(cur_start);
        self.byte.push(cur_b);
        counts[cur_b as usize] += cur_len;
        run_cnt[cur_b as usize] += 1;
        debug_assert_eq!(pos as usize, n);
        self.src_start.push(n as u32);
        self.finish_buckets(&counts, &run_cnt);
    }

    fn finish_buckets(&mut self, counts: &[u32; 256], run_cnt: &[u32; 256]) {
        let r = self.byte.len();
        self.r = r;
        self.img_start.resize(r, 0);
        self.pi.resize(r, 0);
        self.sorted_img_start.resize(r, 0);

        let mut c_off = [0u32; 256];
        let mut p_off = [0u32; 256];
        let mut acc_c = 0u32;
        let mut acc_p = 0u32;
        for c in 0..256 {
            c_off[c] = acc_c;
            acc_c += counts[c];
            p_off[c] = acc_p;
            acc_p += run_cnt[c];
        }

        for a in 0..r {
            let b = self.byte[a] as usize;
            let len = self.src_start[a + 1] - self.src_start[a];
            let d = c_off[b];
            c_off[b] = d + len;
            self.img_start[a] = d;
            let slot = p_off[b] as usize;
            p_off[b] = (slot + 1) as u32;
            self.pi[slot] = a as u32;
            self.sorted_img_start[slot] = d;
        }
    }

    /// Evaluate `FL(y) = LF^{-1}(y)` and `L[FL(y)]` in O(log r) time.
    #[inline]
    pub fn fl_and_byte(&self, y: u32) -> (u32, u8) {
        let idx = self.sorted_img_start.partition_point(|&s| s <= y) - 1;
        let a = self.pi[idx] as usize;
        let off = y - self.sorted_img_start[idx];
        (self.src_start[a] + off, self.byte[a])
    }
}

/// Reusable intermediate band-layer buffers for zero-sort O(M) squaring (Theorem 1).
#[derive(Default)]
pub struct BandLayerU64 {
    pub k: usize,
    pub m: usize,
    pub n: usize,
    pub src_start: Vec<u32>,
    pub img_start: Vec<u32>,
    pub pi: Vec<u32>,
    pub words: Vec<u64>,
}

impl BandLayerU64 {
    pub fn allocated_bytes(&self) -> usize {
        self.src_start.capacity() * 4
            + self.img_start.capacity() * 4
            + self.pi.capacity() * 4
            + self.words.capacity() * 8
    }

    pub fn load_from_base(&mut self, base: &BaseRuns) {
        self.k = 1;
        self.m = base.r;
        self.n = base.n;
        self.src_start.clear();
        self.src_start.extend_from_slice(&base.src_start);
        self.img_start.clear();
        self.img_start.extend_from_slice(&base.img_start);
        self.pi.clear();
        self.pi.extend_from_slice(&base.pi);
        self.words.clear();
        self.words.extend(base.byte.iter().map(|&b| b as u64));
    }
}

#[derive(Default)]
pub struct BandLayerU128 {
    pub k: usize,
    pub m: usize,
    pub n: usize,
    pub src_start: Vec<u32>,
    pub img_start: Vec<u32>,
    pub pi: Vec<u32>,
    pub words: Vec<u128>,
}

impl BandLayerU128 {
    pub fn allocated_bytes(&self) -> usize {
        self.src_start.capacity() * 4
            + self.img_start.capacity() * 4
            + self.pi.capacity() * 4
            + self.words.capacity() * 16
    }

    pub fn load_from_u64(&mut self, src: &BandLayerU64) {
        self.k = src.k;
        self.m = src.m;
        self.n = src.n;
        self.src_start.clear();
        self.src_start.extend_from_slice(&src.src_start);
        self.img_start.clear();
        self.img_start.extend_from_slice(&src.img_start);
        self.pi.clear();
        self.pi.extend_from_slice(&src.pi);
        self.words.clear();
        self.words.extend(src.words.iter().map(|&w| w as u128));
    }
}

/// Scratch arrays reused across squaring passes and blocks.
#[derive(Default)]
pub struct SquareScratch {
    pub base: BaseRuns,
    pub cur64: BandLayerU64,
    pub nxt64: BandLayerU64,
    pub cur128: BandLayerU128,
    pub nxt128: BandLayerU128,
    pub src_off: Vec<u32>,
    pub b_deg: Vec<u32>,
    pub img_off: Vec<u32>,
    pub guards: Vec<GuardEntry>,
    pub adapt_frozen_pi: Vec<u32>,
    pub adapt_active_pi: Vec<u32>,
}

impl SquareScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.base.allocated_bytes()
            + self.cur64.allocated_bytes()
            + self.nxt64.allocated_bytes()
            + self.cur128.allocated_bytes()
            + self.nxt128.allocated_bytes()
            + self.src_off.capacity() * 4
            + self.b_deg.capacity() * 4
            + self.img_off.capacity() * 4
            + self.guards.capacity() * std::mem::size_of::<GuardEntry>()
            + self.adapt_frozen_pi.capacity() * 4
            + self.adapt_active_pi.capacity() * 4
    }
}

/// Theorem 1 zero-sort O(M) composition of `f` (depth <= 4) with itself into `dst` (depth 2k <= 8).
pub fn square_layer_u64(
    src: &BandLayerU64,
    dst: &mut BandLayerU64,
    src_off: &mut Vec<u32>,
    b_deg: &mut Vec<u32>,
    img_off: &mut Vec<u32>,
) {
    let m = src.m;
    let n = src.n;
    dst.k = src.k * 2;
    dst.n = n;
    if m == 0 || n == 0 {
        dst.m = 0;
        dst.src_start.clear();
        dst.src_start.push(0);
        dst.img_start.clear();
        dst.pi.clear();
        dst.words.clear();
        return;
    }

    src_off.clear();
    src_off.resize(m, 0);
    b_deg.clear();
    b_deg.resize(m, 0);

    // Pass A: linear two-pointer sweep counting pieces per `a` and per `b`.
    let pi = &src.pi;
    let s_start = &src.src_start;
    let i_start = &src.img_start;

    let mut u = 0usize;
    let mut b = 0usize;
    let mut a = pi[0] as usize;
    let mut f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
    let mut g_end = s_start[1];
    let mut total = 0usize;

    loop {
        src_off[a] += 1;
        b_deg[b] += 1;
        total += 1;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_end = s_start[b + 1];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
            g_end = s_start[b + 1];
        }
    }

    // Prefix sums: source order & pi-ordered image slots (no inv_pi needed).
    let mut acc_s = 0u32;
    for i in 0..m {
        let d = src_off[i];
        src_off[i] = acc_s;
        acc_s += d;
    }
    img_off.resize(m, 0);
    let mut acc_i = 0u32;
    for &b_idx in pi.iter() {
        let bi = b_idx as usize;
        let d = b_deg[bi];
        img_off[bi] = acc_i;
        acc_i += d;
    }
    debug_assert_eq!(acc_s as usize, total);
    debug_assert_eq!(acc_i as usize, total);

    dst.m = total;
    dst.src_start.resize(total + 1, 0);
    dst.src_start[total] = n as u32;
    dst.img_start.resize(total, 0);
    dst.pi.resize(total, 0);
    dst.words.resize(total, 0);

    // Pass B: populate bands directly in sorted source order AND sorted image permutation.
    let shift = (src.k * 8) as u32;
    let words = &src.words;
    let dst_s = &mut dst.src_start;
    let dst_i = &mut dst.img_start;
    let dst_p = &mut dst.pi;
    let dst_w = &mut dst.words;

    u = 0;
    b = 0;
    a = pi[0] as usize;
    let mut f_start = i_start[a];
    let mut a_src = s_start[a];
    f_end = f_start + (s_start[a + 1] - a_src);
    let mut a_word_shifted = words[a] << shift;

    let mut g_start = s_start[0];
    g_end = s_start[1];
    let mut b_img = i_start[0];
    let mut b_word = words[0];

    loop {
        let lo = f_start.max(g_start);
        let idx = src_off[a] as usize;
        src_off[a] = (idx + 1) as u32;

        dst_s[idx] = a_src + (lo - f_start);
        dst_i[idx] = b_img + (lo - g_start);
        dst_w[idx] = b_word | a_word_shifted;

        let p_slot = img_off[b] as usize;
        img_off[b] = (p_slot + 1) as u32;
        dst_p[p_slot] = idx as u32;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_start = i_start[a];
            a_src = s_start[a];
            f_end = f_start + (s_start[a + 1] - a_src);
            a_word_shifted = words[a] << shift;
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_start = g_end;
            g_end = s_start[b + 1];
            b_img = i_start[b];
            b_word = words[b];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_start = i_start[a];
            a_src = s_start[a];
            f_end = f_start + (s_start[a + 1] - a_src);
            a_word_shifted = words[a] << shift;

            g_start = g_end;
            g_end = s_start[b + 1];
            b_img = i_start[b];
            b_word = words[b];
        }
    }
}

/// Theorem 1 zero-sort O(M) composition for `u128` words (e.g. `k=8 -> k=16`, or `k=4 -> k=8`).
pub fn square_layer_u128(
    src: &BandLayerU128,
    dst: &mut BandLayerU128,
    src_off: &mut Vec<u32>,
    b_deg: &mut Vec<u32>,
    img_off: &mut Vec<u32>,
) {
    let m = src.m;
    let n = src.n;
    dst.k = src.k * 2;
    dst.n = n;
    if m == 0 || n == 0 {
        dst.m = 0;
        dst.src_start.clear();
        dst.src_start.push(0);
        dst.img_start.clear();
        dst.pi.clear();
        dst.words.clear();
        return;
    }

    src_off.clear();
    src_off.resize(m, 0);
    b_deg.clear();
    b_deg.resize(m, 0);

    let pi = &src.pi;
    let s_start = &src.src_start;
    let i_start = &src.img_start;

    let mut u = 0usize;
    let mut b = 0usize;
    let mut a = pi[0] as usize;
    let mut f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
    let mut g_end = s_start[1];
    let mut total = 0usize;

    loop {
        src_off[a] += 1;
        b_deg[b] += 1;
        total += 1;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_end = s_start[b + 1];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_end = i_start[a] + (s_start[a + 1] - s_start[a]);
            g_end = s_start[b + 1];
        }
    }

    let mut acc_s = 0u32;
    for i in 0..m {
        let d = src_off[i];
        src_off[i] = acc_s;
        acc_s += d;
    }
    img_off.resize(m, 0);
    let mut acc_i = 0u32;
    for &b_idx in pi.iter() {
        let bi = b_idx as usize;
        let d = b_deg[bi];
        img_off[bi] = acc_i;
        acc_i += d;
    }

    dst.m = total;
    dst.src_start.resize(total + 1, 0);
    dst.src_start[total] = n as u32;
    dst.img_start.resize(total, 0);
    dst.pi.resize(total, 0);
    dst.words.resize(total, 0);

    let shift = (src.k * 8) as u32;
    let words = &src.words;
    let dst_s = &mut dst.src_start;
    let dst_i = &mut dst.img_start;
    let dst_p = &mut dst.pi;
    let dst_w = &mut dst.words;

    u = 0;
    b = 0;
    a = pi[0] as usize;
    let mut f_start = i_start[a];
    let mut a_src = s_start[a];
    f_end = f_start + (s_start[a + 1] - a_src);
    let mut a_word_shifted = words[a] << shift;

    let mut g_start = s_start[0];
    g_end = s_start[1];
    let mut b_img = i_start[0];
    let mut b_word = words[0];

    loop {
        let lo = f_start.max(g_start);
        let idx = src_off[a] as usize;
        src_off[a] = (idx + 1) as u32;

        dst_s[idx] = a_src + (lo - f_start);
        dst_i[idx] = b_img + (lo - g_start);
        dst_w[idx] = b_word | a_word_shifted;

        let p_slot = img_off[b] as usize;
        img_off[b] = (p_slot + 1) as u32;
        dst_p[p_slot] = idx as u32;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_start = i_start[a];
            a_src = s_start[a];
            f_end = f_start + (s_start[a + 1] - a_src);
            a_word_shifted = words[a] << shift;
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_start = g_end;
            g_end = s_start[b + 1];
            b_img = i_start[b];
            b_word = words[b];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_start = i_start[a];
            a_src = s_start[a];
            f_end = f_start + (s_start[a + 1] - a_src);
            a_word_shifted = words[a] << shift;

            g_start = g_end;
            g_end = s_start[b + 1];
            b_img = i_start[b];
            b_word = words[b];
        }
    }
}

/// Exact piece-count-only squaring step for Stage 0 census at arbitrary depth (e.g. k=32)
/// without storing 32-byte words.
pub fn square_geometry_only(
    src_start: &[u32],
    img_start: &[u32],
    pi: &[u32],
    n: usize,
) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    let m = pi.len();
    if m == 0 || n == 0 {
        return (vec![0], vec![], vec![]);
    }
    let mut src_off = vec![0u32; m];
    let mut b_deg = vec![0u32; m];
    let mut u = 0usize;
    let mut b = 0usize;
    let mut a = pi[0] as usize;
    let mut f_end = img_start[a] + (src_start[a + 1] - src_start[a]);
    let mut g_end = src_start[1];
    let mut total = 0usize;
    loop {
        src_off[a] += 1;
        b_deg[b] += 1;
        total += 1;
        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_end = img_start[a] + (src_start[a + 1] - src_start[a]);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_end = src_start[b + 1];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_end = img_start[a] + (src_start[a + 1] - src_start[a]);
            g_end = src_start[b + 1];
        }
    }
    let mut acc_s = 0u32;
    for i in 0..m {
        let d = src_off[i];
        src_off[i] = acc_s;
        acc_s += d;
    }
    let mut img_off = vec![0u32; m];
    let mut acc_i = 0u32;
    for &b_idx in pi {
        let bi = b_idx as usize;
        let d = b_deg[bi];
        img_off[bi] = acc_i;
        acc_i += d;
    }
    let mut dst_s = vec![0u32; total + 1];
    dst_s[total] = n as u32;
    let mut dst_i = vec![0u32; total];
    let mut dst_p = vec![0u32; total];
    u = 0;
    b = 0;
    a = pi[0] as usize;
    let mut f_start = img_start[a];
    let mut a_src = src_start[a];
    f_end = f_start + (src_start[a + 1] - a_src);
    let mut g_start = src_start[0];
    g_end = src_start[1];
    let mut b_img = img_start[0];
    loop {
        let lo = f_start.max(g_start);
        let idx = src_off[a] as usize;
        src_off[a] = (idx + 1) as u32;
        dst_s[idx] = a_src + (lo - f_start);
        dst_i[idx] = b_img + (lo - g_start);
        let p_slot = img_off[b] as usize;
        img_off[b] = (p_slot + 1) as u32;
        dst_p[p_slot] = idx as u32;
        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            f_start = img_start[a];
            a_src = src_start[a];
            f_end = f_start + (src_start[a + 1] - a_src);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_start = g_end;
            g_end = src_start[b + 1];
            b_img = img_start[b];
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_start = img_start[a];
            a_src = src_start[a];
            f_end = f_start + (src_start[a + 1] - a_src);
            g_start = g_end;
            g_end = src_start[b + 1];
            b_img = img_start[b];
        }
    }
    (dst_s, dst_i, dst_p)
}

/// Predecessor guard entry for Theorem 3 multi-lane stitching.
#[derive(Clone, Copy, Debug)]
pub struct GuardEntry {
    pub row: u32,
    pub emit_len: u8,
    pub stop_anchor: u8,
    pub word: u128,
}

/// Choose up to `s_max` distinct anchor rows with `anchors[0] == orig_ptr`.
pub fn select_anchors(n: usize, orig_ptr: u32, s_max: usize) -> Vec<u32> {
    if n == 0 {
        return Vec::new();
    }
    let s = s_max.min(n).max(1);
    let mut out = Vec::with_capacity(s);
    out.push(orig_ptr);
    if s == 1 {
        return out;
    }
    let step = (n / s).max(1);
    for m in 1..s {
        let r = ((orig_ptr as usize + m * step) % n) as u32;
        if !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

/// Theorem 3: compute predecessor guards for `j = 1..=k_max` from each anchor using `BaseRuns`.
pub fn build_guards(
    base: &BaseRuns,
    anchors: &[u32],
    k_max: usize,
    out_guards: &mut Vec<GuardEntry>,
) {
    out_guards.clear();
    if anchors.is_empty() || base.n == 0 {
        return;
    }
    let mut raw: Vec<GuardEntry> = Vec::with_capacity(anchors.len() * k_max);
    for (m, &anc) in anchors.iter().enumerate() {
        let mut cur = anc;
        let mut word = 0u128;
        for j in 1..=k_max {
            let (prev_row, b) = base.fl_and_byte(cur);
            word |= (b as u128) << (8 * (j - 1));
            raw.push(GuardEntry {
                row: prev_row,
                emit_len: j as u8,
                stop_anchor: m as u8,
                word,
            });
            cur = prev_row;
            // Stop tracing past another anchor (the closer anchor intercepts first).
            if anchors.contains(&cur) {
                break;
            }
        }
    }
    // Sort by (row, emit_len) and keep the smallest emit_len per row.
    raw.sort_unstable_by_key(|g| (g.row, g.emit_len));
    let mut last_row = u32::MAX;
    for g in raw {
        if g.row != last_row {
            out_guards.push(g);
            last_row = g.row;
        }
    }
}

#[inline]
pub fn pack_nav(len: u32, dest_off: u32, dest_band: u32, flags: u64) -> u64 {
    (len as u64) | ((dest_off as u64) << 20) | ((dest_band as u64) << 40) | flags
}

#[inline]
pub fn pack_stop_nav(emit_len: u8, stop_anchor: u8) -> u64 {
    1u64 | ((emit_len as u64) << 20) | ((stop_anchor as u64) << 28) | STOP_BIT
}

/// Compact 16-byte AoS move-pointer band for depth `k <= 8` (`u64` inline word).
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
pub struct MoveBand8 {
    pub nav: u64,
    pub word: u64,
}

/// Packed move-pointer map for depth `k <= 8` (AoS 16 B/band).
#[derive(Default)]
pub struct MoveMap8 {
    pub k: usize,
    pub n: usize,
    pub bands: Vec<MoveBand8>,
    pub anchors: Vec<u32>,
    /// `(band, off)` starting coordinates for each anchor.
    pub anchor_loc: Vec<(u32, u32)>,
    /// Optional diagnostic: sorted source starts retained only when shift-dir control is built.
    pub diag_src_start: Vec<u32>,
}

impl MoveMap8 {
    pub fn allocated_bytes(&self) -> usize {
        self.bands.capacity() * std::mem::size_of::<MoveBand8>()
            + self.anchors.capacity() * 4
            + self.anchor_loc.capacity() * 8
    }

    /// Build `MoveMap8` (Theorem 2 + Theorem 3) from a bijective `BandLayerU64` + `BaseRuns`.
    /// If `max_d > 0`, performs Nishimoto-Tabei `d`-balancing splitting any band whose image
    /// covers `> max_d` source intervals.
    pub fn build_from_layer(
        &mut self,
        layer: &BandLayerU64,
        base: &BaseRuns,
        orig_ptr: u32,
        n_anchors: usize,
        max_d: usize,
        guards: &mut Vec<GuardEntry>,
    ) {
        self.k = layer.k;
        self.n = layer.n;
        self.bands.clear();
        self.anchors.clear();
        self.anchor_loc.clear();
        if layer.n == 0 {
            return;
        }
        debug_assert!(layer.n <= MAX_SUPPORTED_N);

        let use_multi = n_anchors > 1 && layer.n >= 2048;
        if use_multi {
            self.anchors = select_anchors(layer.n, orig_ptr, n_anchors);
        } else {
            self.anchors.push(orig_ptr);
        }
        build_guards(base, &self.anchors, layer.k, guards);

        // Step 1: split bands at guarded rows (and optionally d-balance).
        // Produce final sorted source intervals `(s_start, img_start, word, stop_info)`.
        let m0 = layer.m;
        let mut s_start: Vec<u32> = Vec::with_capacity(m0 + guards.len() * 2 + 1);
        let mut i_start: Vec<u32> = Vec::with_capacity(m0 + guards.len() * 2);
        let mut words: Vec<u64> = Vec::with_capacity(m0 + guards.len() * 2);
        let mut stop_info: Vec<u16> = Vec::with_capacity(m0 + guards.len() * 2); // 0 = normal; else (emit_len | (anc<<8))
        let mut parent_of: Vec<u32> = Vec::with_capacity(m0 + guards.len() * 2);

        let mut g_idx = 0usize;
        for a in 0..m0 {
            let mut cur_s = layer.src_start[a];
            let end_s = layer.src_start[a + 1];
            let base_i = layer.img_start[a];
            let base_s = cur_s;
            let w = layer.words[a];

            while g_idx < guards.len() && guards[g_idx].row < end_s {
                let g = guards[g_idx];
                if g.row > cur_s {
                    s_start.push(cur_s);
                    i_start.push(base_i + (cur_s - base_s));
                    words.push(w);
                    stop_info.push(0);
                    parent_of.push(a as u32);
                }
                s_start.push(g.row);
                i_start.push(base_i + (g.row - base_s));
                words.push(g.word as u64);
                stop_info.push((g.emit_len as u16) | ((g.stop_anchor as u16) << 8));
                parent_of.push(a as u32);
                cur_s = g.row + 1;
                g_idx += 1;
            }
            if cur_s < end_s {
                s_start.push(cur_s);
                i_start.push(base_i + (cur_s - base_s));
                words.push(w);
                stop_info.push(0);
                parent_of.push(a as u32);
            }
        }
        s_start.push(layer.n as u32);

        // Optional Nishimoto-Tabei d-balancing (splitting bands whose image spans > max_d source bands).
        if max_d >= 2 {
            // Build image order of split bands in O(M) using layer.pi.
            let m1 = i_start.len();
            let mut p_deg = vec![0u32; m0];
            for &pa in &parent_of {
                p_deg[pa as usize] += 1;
            }
            let mut p_off = vec![0u32; m0];
            let mut acc = 0u32;
            for &pa in &layer.pi {
                let idx = pa as usize;
                p_off[idx] = acc;
                acc += p_deg[idx];
            }
            let mut pi1 = vec![0u32; m1];
            for idx in 0..m1 {
                let pa = parent_of[idx] as usize;
                let slot = p_off[pa] as usize;
                p_off[pa] = (slot + 1) as u32;
                pi1[slot] = idx as u32;
            }

            // Collect extra split points (at most M / max_d) where an image spans > max_d source bands.
            let mut splits: Vec<u32> = Vec::new();
            let mut b = 0usize;
            for &a_u32 in &pi1 {
                let a = a_u32 as usize;
                if stop_info[a] != 0 {
                    continue;
                }
                let d_lo = i_start[a];
                let d_hi = d_lo + (s_start[a + 1] - s_start[a]);
                while b + 1 < m1 && s_start[b + 1] <= d_lo {
                    b += 1;
                }
                let mut cur_b = b;
                let mut steps = 0usize;
                while cur_b + 1 < m1 && s_start[cur_b + 1] < d_hi {
                    cur_b += 1;
                    steps += 1;
                    if steps == max_d {
                        let cut_img = s_start[cur_b];
                        let cut_src = s_start[a] + (cut_img - d_lo);
                        splits.push(cut_src);
                        steps = 0;
                    }
                }
            }
            if !splits.is_empty() {
                splits.sort_unstable();
                splits.dedup();
                let mut ns = Vec::with_capacity(m1 + splits.len() + 1);
                let mut ni = Vec::with_capacity(m1 + splits.len());
                let mut nw = Vec::with_capacity(m1 + splits.len());
                let mut nst = Vec::with_capacity(m1 + splits.len());
                let mut npa = Vec::with_capacity(m1 + splits.len());
                let mut sp = 0usize;
                for idx in 0..m1 {
                    let mut cs = s_start[idx];
                    let es = s_start[idx + 1];
                    let bi = i_start[idx];
                    let bs = cs;
                    let w = words[idx];
                    let st = stop_info[idx];
                    let pa = parent_of[idx];
                    while sp < splits.len() && splits[sp] < es {
                        if splits[sp] > cs {
                            ns.push(cs);
                            ni.push(bi + (cs - bs));
                            nw.push(w);
                            nst.push(st);
                            npa.push(pa);
                            cs = splits[sp];
                        }
                        sp += 1;
                    }
                    if cs < es {
                        ns.push(cs);
                        ni.push(bi + (cs - bs));
                        nw.push(w);
                        nst.push(st);
                        npa.push(pa);
                    }
                }
                ns.push(layer.n as u32);
                s_start = ns;
                i_start = ni;
                words = nw;
                stop_info = nst;
                parent_of = npa;
            }
        }

        let m_fin = i_start.len();

        // Build final sorted image order in O(M_fin) using parent_of + layer.pi (zero sort!).
        let mut p_deg = vec![0u32; m0];
        for &pa in &parent_of {
            p_deg[pa as usize] += 1;
        }
        let mut p_off = vec![0u32; m0];
        let mut acc = 0u32;
        for &pa in &layer.pi {
            let idx = pa as usize;
            p_off[idx] = acc;
            acc += p_deg[idx];
        }
        let mut pi_fin = vec![0u32; m_fin];
        for idx in 0..m_fin {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            pi_fin[slot] = idx as u32;
        }

        // Theorem 2: O(M_fin) two-pointer sweep to assign `(dest_band, dest_off)`.
        self.bands.resize(m_fin, MoveBand8::default());
        let mut b = 0usize;
        for &a_u32 in &pi_fin {
            let a = a_u32 as usize;
            let d = i_start[a];
            while b + 1 < m_fin && s_start[b + 1] <= d {
                b += 1;
            }
            let st = stop_info[a];
            let nav = if st != 0 {
                pack_stop_nav((st & 0xFF) as u8, (st >> 8) as u8)
            } else {
                let len = s_start[a + 1] - s_start[a];
                let dest_off = d - s_start[b];
                pack_nav(len, dest_off, b as u32, 0)
            };
            self.bands[a] = MoveBand8 {
                nav,
                word: words[a],
            };
        }

        // Locate anchors in O(S log M_fin).
        for &anc in &self.anchors {
            let bi = s_start.partition_point(|&s| s <= anc) - 1;
            self.anchor_loc.push((bi as u32, anc - s_start[bi]));
        }
    }
}

/// Compact 24-byte (padded 32-byte aligned) or SoA move-pointer map for `k <= 16` (`u128` inline word)
/// and for Theorem 4 adaptive depth `(k_short, k_long)`.
#[derive(Default)]
pub struct MoveMap16 {
    pub k_short: usize,
    pub k_long: usize,
    pub is_adaptive: bool,
    pub n: usize,
    pub nav: Vec<u64>,
    pub words: Vec<u128>,
    pub anchors: Vec<u32>,
    pub anchor_loc: Vec<(u32, u32)>,
}

impl MoveMap16 {
    pub fn allocated_bytes(&self) -> usize {
        self.nav.capacity() * 8
            + self.words.capacity() * 16
            + self.anchors.capacity() * 4
            + self.anchor_loc.capacity() * 8
    }

    /// Build uniform `k=16` (or any `BandLayerU128`) move-pointer map.
    pub fn build_from_layer(
        &mut self,
        layer: &BandLayerU128,
        base: &BaseRuns,
        orig_ptr: u32,
        n_anchors: usize,
        guards: &mut Vec<GuardEntry>,
    ) {
        self.k_short = layer.k;
        self.k_long = layer.k;
        self.is_adaptive = false;
        self.n = layer.n;
        self.nav.clear();
        self.words.clear();
        self.anchors.clear();
        self.anchor_loc.clear();
        if layer.n == 0 {
            return;
        }
        debug_assert!(layer.n <= MAX_SUPPORTED_N);

        let use_multi = n_anchors > 1 && layer.n >= 2048;
        if use_multi {
            self.anchors = select_anchors(layer.n, orig_ptr, n_anchors);
        } else {
            self.anchors.push(orig_ptr);
        }
        build_guards(base, &self.anchors, layer.k, guards);

        let m0 = layer.m;
        let cap = m0 + guards.len() * 2;
        let mut s_start: Vec<u32> = Vec::with_capacity(cap + 1);
        let mut i_start: Vec<u32> = Vec::with_capacity(cap);
        let mut words: Vec<u128> = Vec::with_capacity(cap);
        let mut stop_info: Vec<u16> = Vec::with_capacity(cap);
        let mut parent_of: Vec<u32> = Vec::with_capacity(cap);

        let mut g_idx = 0usize;
        for a in 0..m0 {
            let mut cur_s = layer.src_start[a];
            let end_s = layer.src_start[a + 1];
            let base_i = layer.img_start[a];
            let base_s = cur_s;
            let w = layer.words[a];

            while g_idx < guards.len() && guards[g_idx].row < end_s {
                let g = guards[g_idx];
                if g.row > cur_s {
                    s_start.push(cur_s);
                    i_start.push(base_i + (cur_s - base_s));
                    words.push(w);
                    stop_info.push(0);
                    parent_of.push(a as u32);
                }
                s_start.push(g.row);
                i_start.push(base_i + (g.row - base_s));
                words.push(g.word);
                stop_info.push((g.emit_len as u16) | ((g.stop_anchor as u16) << 8));
                parent_of.push(a as u32);
                cur_s = g.row + 1;
                g_idx += 1;
            }
            if cur_s < end_s {
                s_start.push(cur_s);
                i_start.push(base_i + (cur_s - base_s));
                words.push(w);
                stop_info.push(0);
                parent_of.push(a as u32);
            }
        }
        s_start.push(layer.n as u32);
        let m_fin = i_start.len();

        let mut p_deg = vec![0u32; m0];
        for &pa in &parent_of {
            p_deg[pa as usize] += 1;
        }
        let mut p_off = vec![0u32; m0];
        let mut acc = 0u32;
        for &pa in &layer.pi {
            let idx = pa as usize;
            p_off[idx] = acc;
            acc += p_deg[idx];
        }
        let mut pi_fin = vec![0u32; m_fin];
        for idx in 0..m_fin {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            pi_fin[slot] = idx as u32;
        }

        self.nav.resize(m_fin, 0);
        self.words = words;
        let mut b = 0usize;
        for &a_u32 in &pi_fin {
            let a = a_u32 as usize;
            let d = i_start[a];
            while b + 1 < m_fin && s_start[b + 1] <= d {
                b += 1;
            }
            let st = stop_info[a];
            self.nav[a] = if st != 0 {
                pack_stop_nav((st & 0xFF) as u8, (st >> 8) as u8)
            } else {
                let len = s_start[a + 1] - s_start[a];
                let dest_off = d - s_start[b];
                pack_nav(len, dest_off, b as u32, 0)
            };
        }

        for &anc in &self.anchors {
            let bi = s_start.partition_point(|&s| s <= anc) - 1;
            self.anchor_loc.push((bi as u32, anc - s_start[bi]));
        }
    }

    /// Theorem 4: Width-gated adaptive squaring from bijective `BandLayerU64` (depth `k <= 8`)
    /// into mixed depth `{k, 2k}` (`<= 16`), keeping bands with `len < tau` frozen at depth `k`
    /// and composing bands with `len >= tau` to depth `2k`, with zero-sort O(M') move pointers!
    pub fn build_adaptive_from_u64(
        &mut self,
        layer: &BandLayerU64,
        base: &BaseRuns,
        tau: u32,
        orig_ptr: u32,
        n_anchors: usize,
        scratch_src_off: &mut Vec<u32>,
        scratch_b_deg: &mut Vec<u32>,
        scratch_img_off: &mut Vec<u32>,
        guards: &mut Vec<GuardEntry>,
    ) {
        let k = layer.k;
        let n = layer.n;
        let m0 = layer.m;
        self.k_short = k;
        self.k_long = k * 2;
        self.is_adaptive = true;
        self.n = n;
        self.nav.clear();
        self.words.clear();
        self.anchors.clear();
        self.anchor_loc.clear();
        if n == 0 || m0 == 0 {
            return;
        }
        debug_assert!(n <= MAX_SUPPORTED_N);

        let use_multi = n_anchors > 1 && n >= 2048;
        if use_multi {
            self.anchors = select_anchors(n, orig_ptr, n_anchors);
        } else {
            self.anchors.push(orig_ptr);
        }
        build_guards(base, &self.anchors, k * 2, guards);

        // Pass A: count pieces per `a` (1 if frozen, #intersections if active) and active pieces per `b`.
        scratch_src_off.clear();
        scratch_src_off.resize(m0, 0);
        scratch_b_deg.clear();
        scratch_b_deg.resize(m0, 0);

        let pi = &layer.pi;
        let s_start = &layer.src_start;
        let i_start = &layer.img_start;

        let mut u = 0usize;
        let mut b = 0usize;
        let mut frozen_count = 0usize;
        let mut active_count = 0usize;

        while u < m0 {
            let a = pi[u] as usize;
            let len_a = s_start[a + 1] - s_start[a];
            let f_start = i_start[a];
            let f_end = f_start + len_a;
            if len_a < tau {
                scratch_src_off[a] = 1;
                frozen_count += 1;
                u += 1;
                continue;
            }
            // Advance `b` to first band overlapping [f_start, f_end).
            while b + 1 < m0 && s_start[b + 1] <= f_start {
                b += 1;
            }
            let mut cur_b = b;
            while cur_b < m0 && s_start[cur_b] < f_end {
                scratch_src_off[a] += 1;
                scratch_b_deg[cur_b] += 1;
                active_count += 1;
                if s_start[cur_b + 1] >= f_end {
                    break;
                }
                cur_b += 1;
            }
            b = cur_b;
            u += 1;
        }

        let m1 = frozen_count + active_count;
        let mut acc_s = 0u32;
        for i in 0..m0 {
            let d = scratch_src_off[i];
            scratch_src_off[i] = acc_s;
            acc_s += d;
        }
        scratch_img_off.resize(m0, 0);
        let mut acc_a = 0u32;
        for &bi_u32 in pi.iter() {
            let bi = bi_u32 as usize;
            let d = scratch_b_deg[bi];
            scratch_img_off[bi] = acc_a;
            acc_a += d;
        }

        // Pass B: populate adaptive bands in sorted source order + two sorted image lists.
        let mut ad_s = vec![0u32; m1 + 1];
        ad_s[m1] = n as u32;
        let mut ad_i = vec![0u32; m1];
        let mut ad_w = vec![0u128; m1];
        let mut ad_long = vec![false; m1];
        let mut frozen_pi = Vec::with_capacity(frozen_count);
        let mut active_pi = vec![0u32; active_count];

        let shift = (k * 8) as u32;
        let words = &layer.words;
        u = 0;
        b = 0;
        while u < m0 {
            let a = pi[u] as usize;
            let a_src = s_start[a];
            let len_a = s_start[a + 1] - a_src;
            let f_start = i_start[a];
            let f_end = f_start + len_a;
            if len_a < tau {
                let idx = scratch_src_off[a] as usize;
                scratch_src_off[a] = (idx + 1) as u32;
                ad_s[idx] = a_src;
                ad_i[idx] = f_start;
                ad_w[idx] = words[a] as u128;
                ad_long[idx] = false;
                frozen_pi.push(idx as u32);
                u += 1;
                continue;
            }
            let a_word_shifted = (words[a] as u128) << shift;
            while b + 1 < m0 && s_start[b + 1] <= f_start {
                b += 1;
            }
            let mut cur_b = b;
            while cur_b < m0 && s_start[cur_b] < f_end {
                let g_start = s_start[cur_b];
                let lo = f_start.max(g_start);
                let idx = scratch_src_off[a] as usize;
                scratch_src_off[a] = (idx + 1) as u32;
                ad_s[idx] = a_src + (lo - f_start);
                ad_i[idx] = i_start[cur_b] + (lo - g_start);
                ad_w[idx] = (words[cur_b] as u128) | a_word_shifted;
                ad_long[idx] = true;

                let p_slot = scratch_img_off[cur_b] as usize;
                scratch_img_off[cur_b] = (p_slot + 1) as u32;
                active_pi[p_slot] = idx as u32;

                if s_start[cur_b + 1] >= f_end {
                    break;
                }
                cur_b += 1;
            }
            b = cur_b;
            u += 1;
        }

        // Step 2: split adaptive bands at guarded rows (preserving parent_of for zero-sort sweeps).
        let cap = m1 + guards.len() * 2;
        let mut fs: Vec<u32> = Vec::with_capacity(cap + 1);
        let mut fi: Vec<u32> = Vec::with_capacity(cap);
        let mut fw: Vec<u128> = Vec::with_capacity(cap);
        let mut f_long: Vec<bool> = Vec::with_capacity(cap);
        let mut f_stop: Vec<u16> = Vec::with_capacity(cap);
        let mut f_parent: Vec<u32> = Vec::with_capacity(cap);

        let mut g_idx = 0usize;
        for a in 0..m1 {
            let mut cur_s = ad_s[a];
            let end_s = ad_s[a + 1];
            let base_i = ad_i[a];
            let base_s = cur_s;
            let w = ad_w[a];
            let is_l = ad_long[a];

            while g_idx < guards.len() && guards[g_idx].row < end_s {
                let g = guards[g_idx];
                if g.row > cur_s {
                    fs.push(cur_s);
                    fi.push(base_i + (cur_s - base_s));
                    fw.push(w);
                    f_long.push(is_l);
                    f_stop.push(0);
                    f_parent.push(a as u32);
                }
                fs.push(g.row);
                fi.push(base_i + (g.row - base_s));
                fw.push(g.word);
                f_long.push(false);
                f_stop.push((g.emit_len as u16) | ((g.stop_anchor as u16) << 8));
                f_parent.push(a as u32);
                cur_s = g.row + 1;
                g_idx += 1;
            }
            if cur_s < end_s {
                fs.push(cur_s);
                fi.push(base_i + (cur_s - base_s));
                fw.push(w);
                f_long.push(is_l);
                f_stop.push(0);
                f_parent.push(a as u32);
            }
        }
        fs.push(n as u32);
        let m_fin = fi.len();

        // Map each parent `a in 0..m1` to its contiguous range of split children in `0..m_fin`.
        let mut c_start = vec![0u32; m1 + 1];
        for &pa in &f_parent {
            c_start[pa as usize + 1] += 1;
        }
        for i in 0..m1 {
            c_start[i + 1] += c_start[i];
        }

        // Theorem 4: two zero-sort O(M_fin) two-pointer sweeps (frozen_pi and active_pi)!
        self.nav.resize(m_fin, 0);
        self.words = fw;

        let mut sweep_list = |list: &[u32]| {
            let mut dst_b = 0usize;
            for &pa_u32 in list {
                let pa = pa_u32 as usize;
                let lo_c = c_start[pa] as usize;
                let hi_c = c_start[pa + 1] as usize;
                for c in lo_c..hi_c {
                    let d = fi[c];
                    while dst_b + 1 < m_fin && fs[dst_b + 1] <= d {
                        dst_b += 1;
                    }
                    let st = f_stop[c];
                    self.nav[c] = if st != 0 {
                        pack_stop_nav((st & 0xFF) as u8, (st >> 8) as u8)
                    } else {
                        let len = fs[c + 1] - fs[c];
                        let dest_off = d - fs[dst_b];
                        let flag = if f_long[c] { ADAPT_LONG_BIT } else { 0 };
                        pack_nav(len, dest_off, dst_b as u32, flag)
                    };
                }
            }
        };
        sweep_list(&frozen_pi);
        sweep_list(&active_pi);

        for &anc in &self.anchors {
            let bi = fs.partition_point(|&s| s <= anc) - 1;
            self.anchor_loc.push((bi as u32, anc - fs[bi]));
        }
    }
}

/// Matched Shift-6 binary-search directory control on the exact same `BandLayerU64` bands
/// (isolates Rule A: move-pointer vs shift-6 directory from `v5_band_native_k8`).
#[derive(Default)]
pub struct ShiftDirMap8 {
    pub k: usize,
    pub n: usize,
    pub src_start: Vec<u32>,
    pub img_start: Vec<u32>,
    pub words: Vec<u64>,
    pub dir: Vec<u32>, // shift-6 directory: dir[row >> 6] = first band ending > (row & !63)
}

impl ShiftDirMap8 {
    pub fn build_from_layer(&mut self, layer: &BandLayerU64) {
        self.k = layer.k;
        self.n = layer.n;
        self.src_start.clear();
        self.src_start.extend_from_slice(&layer.src_start);
        self.img_start.clear();
        self.img_start.extend_from_slice(&layer.img_start);
        self.words.clear();
        self.words.extend_from_slice(&layer.words);
        let dlen = (layer.n >> 6) + 2;
        self.dir.resize(dlen, 0);
        let m = layer.m;
        let mut b = 0usize;
        for g in 0..dlen {
            let row = (g << 6) as u32;
            while b + 1 < m && self.src_start[b + 1] <= row {
                b += 1;
            }
            self.dir[g] = b as u32;
        }
    }

    /// 1-lane consumer using shift-6 directory + binary search (exact match to `v5_band_native`).
    pub fn consume_1lane(&self, orig_ptr: u32, out: &mut Vec<u8>) {
        let n = self.n;
        let k = self.k;
        out.clear();
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        let s = &self.src_start;
        let d = &self.img_start;
        let w = &self.words;
        let dir = &self.dir;
        let m = d.len();

        let mut x = orig_ptr;
        let mut pos = n;
        while pos >= k {
            let lo = dir[(x >> 6) as usize] as usize;
            let hi = (dir[((x >> 6) + 1) as usize] as usize + 1).min(m);
            let mut l = lo;
            let mut r = hi;
            while l + 1 < r {
                let mid = (l + r) >> 1;
                if s[mid] <= x {
                    l = mid;
                } else {
                    r = mid;
                }
            }
            let bytes = w[l].to_le_bytes();
            pos -= k;
            out[pos..pos + k].copy_from_slice(&bytes[..k]);
            x = d[l] + (x - s[l]);
        }
        if pos > 0 {
            let lo = dir[(x >> 6) as usize] as usize;
            let hi = (dir[((x >> 6) + 1) as usize] as usize + 1).min(m);
            let mut l = lo;
            let mut r = hi;
            while l + 1 < r {
                let mid = (l + r) >> 1;
                if s[mid] <= x {
                    l = mid;
                } else {
                    r = mid;
                }
            }
            let bytes = w[l].to_le_bytes();
            // Last `pos` bytes of the block are the HIGH `pos` bytes of the k-byte LF word!
            out[..pos].copy_from_slice(&bytes[k - pos..k]);
        }
    }
}

/// Reusable 32 KiB slab pool for multi-lane backward emission + stitching.
#[derive(Default)]
pub struct ConsumerScratch {
    pub slabs: Vec<Box<[u8; SLAB_SIZE]>>,
    pub free_slabs: Vec<usize>,
    /// Per-anchor chain of `(slab_id, start_cursor_in_slab)` in emission order (first emitted = latest output bytes).
    pub arc_slabs: Vec<Vec<(usize, usize)>>,
    pub arc_stop_anchor: Vec<u8>,
    pub arc_bytes: Vec<usize>,
}

impl ConsumerScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.slabs.len() * SLAB_SIZE
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB_SIZE]>>()
            + self.free_slabs.capacity() * std::mem::size_of::<usize>()
    }

    pub fn reset(&mut self, n_anchors: usize) {
        self.free_slabs.clear();
        for i in (0..self.slabs.len()).rev() {
            self.free_slabs.push(i);
        }
        self.arc_slabs.resize_with(n_anchors, Vec::new);
        for v in &mut self.arc_slabs[..n_anchors] {
            v.clear();
        }
        self.arc_stop_anchor.resize(n_anchors, 0);
        self.arc_bytes.resize(n_anchors, 0);
        for b in &mut self.arc_bytes[..n_anchors] {
            *b = 0;
        }
    }

    #[inline]
    fn alloc_slab(&mut self) -> usize {
        if let Some(id) = self.free_slabs.pop() {
            id
        } else {
            let id = self.slabs.len();
            self.slabs.push(Box::new([0u8; SLAB_SIZE]));
            id
        }
    }
}

fn repeat_cycle(out: &mut [u8], m: usize) {
    let n = out.len();
    if m == 0 || m >= n {
        return;
    }
    out.copy_within(n - m.., 0);
    let mut have = m;
    while have < n {
        let take = have.min(n - have);
        out.copy_within(..take, have);
        have += take;
    }
}

impl ConsumerScratch {
    /// Stitch arcs starting from anchor 0 (`orig_ptr`) backward into `out[0..n]`.
    fn stitch(&self, n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.resize(n, 0);
        let mut pos = n;
        let mut cur_anc = 0usize;
        let mut cycle_len = 0usize;
        loop {
            for &(slab_id, start_cur) in &self.arc_slabs[cur_anc] {
                let slab = &self.slabs[slab_id];
                let avail = SLAB_SIZE - start_cur;
                let take = avail.min(pos);
                pos -= take;
                out[pos..pos + take].copy_from_slice(&slab[SLAB_SIZE - take..SLAB_SIZE]);
                cycle_len += take;
                if pos == 0 {
                    return;
                }
            }
            cur_anc = self.arc_stop_anchor[cur_anc] as usize;
            if cur_anc == 0 {
                // Completed orig_ptr's cycle of length cycle_len < n!
                repeat_cycle(out, cycle_len);
                return;
            }
        }
    }
}

/// 1-lane exact consumer for `MoveMap8` (exact for arbitrary multi-cycle/periodic bijections).
pub fn consume_move8_1lane(map: &MoveMap8, out: &mut Vec<u8>) {
    let n = map.n;
    let k = map.k;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let bands = &map.bands;
    let (mut b, mut off) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    while pos > 0 {
        let entry = bands[b];
        let nav = entry.nav;
        if (nav as i64) < 0 {
            let emit_len = ((nav >> 20) & 0xFF) as usize;
            let take = emit_len.min(pos);
            let bytes = entry.word.to_le_bytes();
            pos -= take;
            out[pos..pos + take].copy_from_slice(&bytes[emit_len - take..emit_len]);
            let cycle_len = n - pos;
            if cycle_len < n {
                repeat_cycle(out, cycle_len);
            }
            return;
        }
        let bytes = entry.word.to_le_bytes();
        if pos >= k {
            pos -= k;
            out[pos..pos + k].copy_from_slice(&bytes[..k]);
        } else {
            out[..pos].copy_from_slice(&bytes[k - pos..k]);
            return;
        }

        let mut nb = ((nav >> 40) & MASK20) as usize;
        let mut no = ((nav >> 20) & MASK20) + off;
        loop {
            let nlen = bands[nb].nav & MASK20;
            if no < nlen {
                break;
            }
            no -= nlen;
            nb += 1;
        }
        b = nb;
        off = no;
    }
}

/// Specialized fast 1-lane consumer for `k = 8` (fixed 8-byte unaligned write).
pub fn consume_move8_k8_1lane(map: &MoveMap8, out: &mut Vec<u8>) {
    debug_assert_eq!(map.k, 8);
    let n = map.n;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let bands = &map.bands;
    let (mut b, mut off) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    while pos >= 8 {
        let entry = bands[b];
        let nav = entry.nav;
        if (nav as i64) < 0 {
            let emit_len = ((nav >> 20) & 0xFF) as usize;
            let bytes = entry.word.to_le_bytes();
            pos -= emit_len;
            out[pos..pos + emit_len].copy_from_slice(&bytes[..emit_len]);
            let cycle_len = n - pos;
            if cycle_len < n {
                repeat_cycle(out, cycle_len);
            }
            return;
        }
        pos -= 8;
        out[pos..pos + 8].copy_from_slice(&entry.word.to_le_bytes());

        let mut nb = ((nav >> 40) & MASK20) as usize;
        let mut no = ((nav >> 20) & MASK20) + off;
        loop {
            let nlen = bands[nb].nav & MASK20;
            if no < nlen {
                break;
            }
            no -= nlen;
            nb += 1;
        }
        b = nb;
        off = no;
    }
    if pos > 0 {
        let entry = bands[b];
        let nav = entry.nav;
        let bytes = entry.word.to_le_bytes();
        if (nav as i64) < 0 {
            let emit_len = ((nav >> 20) & 0xFF) as usize;
            let take = emit_len.min(pos);
            pos -= take;
            out[pos..pos + take].copy_from_slice(&bytes[emit_len - take..emit_len]);
            let cycle_len = n - pos;
            if cycle_len < n {
                repeat_cycle(out, cycle_len);
            }
        } else {
            out[..pos].copy_from_slice(&bytes[8 - pos..8]);
        }
    }
}

/// Generic `L`-lane predecessor-guarded consumer for `MoveMap8` (`k = 8` fast path, `L = 4` or `8`).
pub fn consume_move8_multilane<const L: usize>(
    map: &MoveMap8,
    scratch: &mut ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        if map.k == 8 {
            consume_move8_k8_1lane(map, out);
        } else {
            consume_move8_1lane(map, out);
        }
        return;
    }
    let k = map.k;
    let bands = &map.bands;
    scratch.reset(s);

    let mut lane_anc = [0usize; L];
    let mut lane_b = [0usize; L];
    let mut lane_off = [0u64; L];
    let mut lane_slab = [0usize; L];
    let mut lane_cur = [SLAB_SIZE; L];
    let mut lane_active = [false; L];
    let mut lane_emitted = [0usize; L];

    let mut next_anc = 0usize;
    let mut active_cnt = 0usize;
    for l in 0..L {
        if next_anc < s {
            lane_anc[l] = next_anc;
            lane_b[l] = map.anchor_loc[next_anc].0 as usize;
            lane_off[l] = map.anchor_loc[next_anc].1 as u64;
            lane_slab[l] = scratch.alloc_slab();
            lane_cur[l] = SLAB_SIZE;
            lane_active[l] = true;
            lane_emitted[l] = 0;
            next_anc += 1;
            active_cnt += 1;
        }
    }

    while active_cnt > 0 {
        // Fast synchronous round when all L lanes are active and have room in current slab.
        if active_cnt == L {
            let mut all_ok = true;
            for l in 0..L {
                if lane_cur[l] < k || lane_emitted[l] >= n {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                // Issue L independent loads first (encouraging OoO MLP across lanes).
                let mut entries = [MoveBand8::default(); L];
                let mut any_stop = false;
                for l in 0..L {
                    let e = bands[lane_b[l]];
                    entries[l] = e;
                    if (e.nav as i64) < 0 {
                        any_stop = true;
                    }
                }
                if !any_stop {
                    if k == 8 {
                        for l in 0..L {
                            let e = entries[l];
                            let cur = lane_cur[l] - 8;
                            lane_cur[l] = cur;
                            scratch.slabs[lane_slab[l]][cur..cur + 8]
                                .copy_from_slice(&e.word.to_le_bytes());
                            lane_emitted[l] += 8;

                            let nav = e.nav;
                            let mut nb = ((nav >> 40) & MASK20) as usize;
                            let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                            while no >= (bands[nb].nav & MASK20) {
                                no -= bands[nb].nav & MASK20;
                                nb += 1;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                        }
                    } else {
                        for l in 0..L {
                            let e = entries[l];
                            let cur = lane_cur[l] - k;
                            lane_cur[l] = cur;
                            let bytes = e.word.to_le_bytes();
                            scratch.slabs[lane_slab[l]][cur..cur + k].copy_from_slice(&bytes[..k]);
                            lane_emitted[l] += k;

                            let nav = e.nav;
                            let mut nb = ((nav >> 40) & MASK20) as usize;
                            let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                            while no >= (bands[nb].nav & MASK20) {
                                no -= bands[nb].nav & MASK20;
                                nb += 1;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                        }
                    }
                    continue;
                }
            }
        }

        // Slow/boundary/drain per-lane step.
        for l in 0..L {
            if !lane_active[l] {
                continue;
            }
            if lane_emitted[l] >= n {
                // Separate-cycle safety cap: retire arc cleanly.
                let anc = lane_anc[l];
                if lane_cur[l] < SLAB_SIZE {
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                } else {
                    scratch.free_slabs.push(lane_slab[l]);
                }
                scratch.arc_stop_anchor[anc] = anc as u8;
                scratch.arc_bytes[anc] = lane_emitted[l];
                if next_anc < s {
                    lane_anc[l] = next_anc;
                    lane_b[l] = map.anchor_loc[next_anc].0 as usize;
                    lane_off[l] = map.anchor_loc[next_anc].1 as u64;
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                    lane_emitted[l] = 0;
                    next_anc += 1;
                } else {
                    lane_active[l] = false;
                    active_cnt -= 1;
                }
                continue;
            }

            let e = bands[lane_b[l]];
            let nav = e.nav;
            if (nav as i64) < 0 {
                let emit_len = ((nav >> 20) & 0xFF) as usize;
                let stop_anc = ((nav >> 28) & 0xFF) as u8;
                if lane_cur[l] < emit_len {
                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                }
                let cur = lane_cur[l] - emit_len;
                lane_cur[l] = cur;
                let bytes = e.word.to_le_bytes();
                scratch.slabs[lane_slab[l]][cur..cur + emit_len]
                    .copy_from_slice(&bytes[..emit_len]);
                lane_emitted[l] += emit_len;

                let anc = lane_anc[l];
                scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                scratch.arc_stop_anchor[anc] = stop_anc;
                scratch.arc_bytes[anc] = lane_emitted[l];

                if next_anc < s {
                    lane_anc[l] = next_anc;
                    lane_b[l] = map.anchor_loc[next_anc].0 as usize;
                    lane_off[l] = map.anchor_loc[next_anc].1 as u64;
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                    lane_emitted[l] = 0;
                    next_anc += 1;
                } else {
                    lane_active[l] = false;
                    active_cnt -= 1;
                }
            } else {
                if lane_cur[l] < k {
                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                }
                let cur = lane_cur[l] - k;
                lane_cur[l] = cur;
                let bytes = e.word.to_le_bytes();
                scratch.slabs[lane_slab[l]][cur..cur + k].copy_from_slice(&bytes[..k]);
                lane_emitted[l] += k;

                let mut nb = ((nav >> 40) & MASK20) as usize;
                let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                while no >= (bands[nb].nav & MASK20) {
                    no -= bands[nb].nav & MASK20;
                    nb += 1;
                }
                lane_b[l] = nb;
                lane_off[l] = no;
            }
        }
    }

    scratch.stitch(n, out);
}

/// 1-lane exact consumer for `MoveMap16` (both uniform `k=16` and Theorem 4 adaptive `{k_short, k_long}`).
pub fn consume_move16_1lane(map: &MoveMap16, out: &mut Vec<u8>) {
    let n = map.n;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let navs = &map.nav;
    let words = &map.words;
    let (mut b, mut off) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    if !map.is_adaptive && map.k_short == 16 {
        while pos >= 16 {
            let nav = navs[b];
            if (nav as i64) < 0 {
                let emit_len = ((nav >> 20) & 0xFF) as usize;
                let bytes = words[b].to_le_bytes();
                pos -= emit_len;
                out[pos..pos + emit_len].copy_from_slice(&bytes[..emit_len]);
                let cycle_len = n - pos;
                if cycle_len < n {
                    repeat_cycle(out, cycle_len);
                }
                return;
            }
            pos -= 16;
            out[pos..pos + 16].copy_from_slice(&words[b].to_le_bytes());

            let mut nb = ((nav >> 40) & MASK20) as usize;
            let mut no = ((nav >> 20) & MASK20) + off;
            while no >= (navs[nb] & MASK20) {
                no -= navs[nb] & MASK20;
                nb += 1;
            }
            b = nb;
            off = no;
        }
        if pos > 0 {
            let nav = navs[b];
            let bytes = words[b].to_le_bytes();
            if (nav as i64) < 0 {
                let emit_len = ((nav >> 20) & 0xFF) as usize;
                let take = emit_len.min(pos);
                pos -= take;
                out[pos..pos + take].copy_from_slice(&bytes[emit_len - take..emit_len]);
                let cycle_len = n - pos;
                if cycle_len < n {
                    repeat_cycle(out, cycle_len);
                }
            } else {
                out[..pos].copy_from_slice(&bytes[16 - pos..16]);
            }
        }
    } else {
        let ks = map.k_short;
        let kl = map.k_long;
        while pos > 0 {
            let nav = navs[b];
            if (nav as i64) < 0 {
                let emit_len = ((nav >> 20) & 0xFF) as usize;
                let take = emit_len.min(pos);
                let bytes = words[b].to_le_bytes();
                pos -= take;
                out[pos..pos + take].copy_from_slice(&bytes[emit_len - take..emit_len]);
                let cycle_len = n - pos;
                if cycle_len < n {
                    repeat_cycle(out, cycle_len);
                }
                return;
            }
            let step_k = if (nav & ADAPT_LONG_BIT) != 0 { kl } else { ks };
            let bytes = words[b].to_le_bytes();
            if pos >= step_k {
                pos -= step_k;
                out[pos..pos + step_k].copy_from_slice(&bytes[..step_k]);
            } else {
                out[..pos].copy_from_slice(&bytes[step_k - pos..step_k]);
                return;
            }
            let mut nb = ((nav >> 40) & MASK20) as usize;
            let mut no = ((nav >> 20) & MASK20) + off;
            while no >= (navs[nb] & MASK20) {
                no -= navs[nb] & MASK20;
                nb += 1;
            }
            b = nb;
            off = no;
        }
    }
}

/// Multi-lane consumer for `MoveMap16` (both uniform `k=16` and adaptive `{k_short, k_long}`).
pub fn consume_move16_multilane<const L: usize>(
    map: &MoveMap16,
    scratch: &mut ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        consume_move16_1lane(map, out);
        return;
    }
    let ks = map.k_short;
    let kl = map.k_long;
    let uniform16 = !map.is_adaptive && ks == 16;
    let navs = &map.nav;
    let words = &map.words;
    scratch.reset(s);

    let mut lane_anc = [0usize; L];
    let mut lane_b = [0usize; L];
    let mut lane_off = [0u64; L];
    let mut lane_slab = [0usize; L];
    let mut lane_cur = [SLAB_SIZE; L];
    let mut lane_active = [false; L];
    let mut lane_emitted = [0usize; L];

    let mut next_anc = 0usize;
    let mut active_cnt = 0usize;
    for l in 0..L {
        if next_anc < s {
            lane_anc[l] = next_anc;
            lane_b[l] = map.anchor_loc[next_anc].0 as usize;
            lane_off[l] = map.anchor_loc[next_anc].1 as u64;
            lane_slab[l] = scratch.alloc_slab();
            lane_cur[l] = SLAB_SIZE;
            lane_active[l] = true;
            lane_emitted[l] = 0;
            next_anc += 1;
            active_cnt += 1;
        }
    }

    while active_cnt > 0 {
        if active_cnt == L {
            let mut all_ok = true;
            for l in 0..L {
                if lane_cur[l] < kl || lane_emitted[l] >= n {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                let mut lnav = [0u64; L];
                let mut any_stop = false;
                for l in 0..L {
                    let nv = navs[lane_b[l]];
                    lnav[l] = nv;
                    if (nv as i64) < 0 {
                        any_stop = true;
                    }
                }
                if !any_stop {
                    if uniform16 {
                        for l in 0..L {
                            let b = lane_b[l];
                            let cur = lane_cur[l] - 16;
                            lane_cur[l] = cur;
                            scratch.slabs[lane_slab[l]][cur..cur + 16]
                                .copy_from_slice(&words[b].to_le_bytes());
                            lane_emitted[l] += 16;

                            let nav = lnav[l];
                            let mut nb = ((nav >> 40) & MASK20) as usize;
                            let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                            while no >= (navs[nb] & MASK20) {
                                no -= navs[nb] & MASK20;
                                nb += 1;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                        }
                    } else {
                        for l in 0..L {
                            let b = lane_b[l];
                            let nav = lnav[l];
                            let step_k = if (nav & ADAPT_LONG_BIT) != 0 { kl } else { ks };
                            let cur = lane_cur[l] - step_k;
                            lane_cur[l] = cur;
                            let bytes = words[b].to_le_bytes();
                            scratch.slabs[lane_slab[l]][cur..cur + step_k]
                                .copy_from_slice(&bytes[..step_k]);
                            lane_emitted[l] += step_k;

                            let mut nb = ((nav >> 40) & MASK20) as usize;
                            let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                            while no >= (navs[nb] & MASK20) {
                                no -= navs[nb] & MASK20;
                                nb += 1;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                        }
                    }
                    continue;
                }
            }
        }

        for l in 0..L {
            if !lane_active[l] {
                continue;
            }
            if lane_emitted[l] >= n {
                let anc = lane_anc[l];
                if lane_cur[l] < SLAB_SIZE {
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                } else {
                    scratch.free_slabs.push(lane_slab[l]);
                }
                scratch.arc_stop_anchor[anc] = anc as u8;
                scratch.arc_bytes[anc] = lane_emitted[l];
                if next_anc < s {
                    lane_anc[l] = next_anc;
                    lane_b[l] = map.anchor_loc[next_anc].0 as usize;
                    lane_off[l] = map.anchor_loc[next_anc].1 as u64;
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                    lane_emitted[l] = 0;
                    next_anc += 1;
                } else {
                    lane_active[l] = false;
                    active_cnt -= 1;
                }
                continue;
            }

            let b = lane_b[l];
            let nav = navs[b];
            if (nav as i64) < 0 {
                let emit_len = ((nav >> 20) & 0xFF) as usize;
                let stop_anc = ((nav >> 28) & 0xFF) as u8;
                if lane_cur[l] < emit_len {
                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                }
                let cur = lane_cur[l] - emit_len;
                lane_cur[l] = cur;
                let bytes = words[b].to_le_bytes();
                scratch.slabs[lane_slab[l]][cur..cur + emit_len]
                    .copy_from_slice(&bytes[..emit_len]);
                lane_emitted[l] += emit_len;

                let anc = lane_anc[l];
                scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                scratch.arc_stop_anchor[anc] = stop_anc;
                scratch.arc_bytes[anc] = lane_emitted[l];

                if next_anc < s {
                    lane_anc[l] = next_anc;
                    lane_b[l] = map.anchor_loc[next_anc].0 as usize;
                    lane_off[l] = map.anchor_loc[next_anc].1 as u64;
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                    lane_emitted[l] = 0;
                    next_anc += 1;
                } else {
                    lane_active[l] = false;
                    active_cnt -= 1;
                }
            } else {
                let step_k = if (nav & ADAPT_LONG_BIT) != 0 { kl } else { ks };
                if lane_cur[l] < step_k {
                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    lane_slab[l] = scratch.alloc_slab();
                    lane_cur[l] = SLAB_SIZE;
                }
                let cur = lane_cur[l] - step_k;
                lane_cur[l] = cur;
                let bytes = words[b].to_le_bytes();
                scratch.slabs[lane_slab[l]][cur..cur + step_k].copy_from_slice(&bytes[..step_k]);
                lane_emitted[l] += step_k;

                let mut nb = ((nav >> 40) & MASK20) as usize;
                let mut no = ((nav >> 20) & MASK20) + lane_off[l];
                while no >= (navs[nb] & MASK20) {
                    no -= navs[nb] & MASK20;
                    nb += 1;
                }
                lane_b[l] = nb;
                lane_off[l] = no;
            }
        }
    }

    scratch.stitch(n, out);
}

/// Measure chase-step diagnostics (total steps, extra while iterations, max while iterations)
/// during a 1-lane walk of `MoveMap8`.
pub fn diagnose_chase_move8(map: &MoveMap8) -> (usize, usize, usize) {
    let n = map.n;
    let k = map.k;
    if n == 0 {
        return (0, 0, 0);
    }
    let bands = &map.bands;
    let (mut b, mut off) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;
    let mut steps = 0usize;
    let mut extra = 0usize;
    let mut max_extra = 0usize;
    while pos >= k {
        let nav = bands[b].nav;
        if (nav as i64) < 0 {
            steps += 1;
            break;
        }
        pos -= k;
        steps += 1;
        let mut nb = ((nav >> 40) & MASK20) as usize;
        let mut no = ((nav >> 20) & MASK20) + off;
        let mut it = 0usize;
        while no >= (bands[nb].nav & MASK20) {
            no -= bands[nb].nav & MASK20;
            nb += 1;
            it += 1;
        }
        extra += it;
        if it > max_extra {
            max_extra = it;
        }
        b = nb;
        off = no;
    }
    (steps, extra, max_extra)
}

/// Convenience: build `cur64` at depth `k in {1, 2, 4, 8}` from `BaseRuns`.
pub fn build_layer_u64_to_depth(scratch: &mut SquareScratch, depth: usize) {
    debug_assert!(matches!(depth, 1 | 2 | 4 | 8));
    scratch.cur64.load_from_base(&scratch.base);
    let mut k = 1usize;
    while k < depth {
        square_layer_u64(
            &scratch.cur64,
            &mut scratch.nxt64,
            &mut scratch.src_off,
            &mut scratch.b_deg,
            &mut scratch.img_off,
        );
        std::mem::swap(&mut scratch.cur64, &mut scratch.nxt64);
        k *= 2;
    }
}

/// Convenience: build `cur128` at depth `16` from `BaseRuns`.
pub fn build_layer_u128_k16(scratch: &mut SquareScratch) {
    build_layer_u64_to_depth(scratch, 8);
    scratch.cur128.load_from_u64(&scratch.cur64);
    square_layer_u128(
        &scratch.cur128,
        &mut scratch.nxt128,
        &mut scratch.src_off,
        &mut scratch.b_deg,
        &mut scratch.img_off,
    );
    std::mem::swap(&mut scratch.cur128, &mut scratch.nxt128);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::bwt::{build, walk, TVector};

    fn oracle_walk(l: &[u8], orig_ptr: u32) -> Vec<u8> {
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(l, &counts, &mut tv);
        let mut out = Vec::with_capacity(l.len());
        walk(&tv, orig_ptr, &mut out);
        out
    }

    fn verify_all_modes(l: &[u8], orig_ptr: u32, check_multilane_small: bool) {
        let expected = oracle_walk(l, orig_ptr);
        let mut sq = SquareScratch::default();
        let mut map8 = MoveMap8::default();
        let mut map16 = MoveMap16::default();
        let mut sdir = ShiftDirMap8::default();
        let mut cs = ConsumerScratch::default();
        let mut out = Vec::new();

        sq.base.build_from_l(l);

        // Verify Theorem 1 + Theorem 2 for k in {1, 2, 4, 8} + d=4 balancing + ShiftDir.
        for &depth in &[1usize, 2, 4, 8] {
            build_layer_u64_to_depth(&mut sq, depth);
            // Check sorted image order invariant of Theorem 1!
            let mut prev_img = 0u32;
            for &a_u32 in &sq.cur64.pi {
                let a = a_u32 as usize;
                assert_eq!(sq.cur64.img_start[a], prev_img);
                prev_img += sq.cur64.src_start[a + 1] - sq.cur64.src_start[a];
            }
            assert_eq!(prev_img as usize, l.len());

            for &max_d in &[0usize, 4] {
                map8.build_from_layer(&sq.cur64, &sq.base, orig_ptr, 1, max_d, &mut sq.guards);
                consume_move8_1lane(&map8, &mut out);
                assert_eq!(out, expected, "1lane k={depth} d={max_d} n={}", l.len());
            }

            if depth == 8 {
                // ShiftDirMap8 is the unguarded shift-6 directory control (exact on single-cycle L)
                let mut cur = orig_ptr;
                let mut clen = 0usize;
                loop {
                    let (prev, _) = sq.base.fl_and_byte(cur);
                    clen += 1;
                    if prev == orig_ptr || clen > l.len() {
                        break;
                    }
                    cur = prev;
                }
                if clen == l.len() {
                    sdir.build_from_layer(&sq.cur64);
                    sdir.consume_1lane(orig_ptr, &mut out);
                    assert_eq!(out, expected, "shift_dir k=8 n={}", l.len());
                }

                // Force multi-lane check even on tiny n by directly constructing guards!
                if check_multilane_small && l.len() >= 2 {
                    map8.k = sq.cur64.k;
                    map8.n = sq.cur64.n;
                    // Build with explicit multi-anchor helper for small-n exhaustive test.
                    build_forced_multilane_map8(
                        &mut map8,
                        &sq.cur64,
                        &sq.base,
                        orig_ptr,
                        3,
                        &mut sq.guards,
                    );
                    consume_move8_multilane::<4>(&map8, &mut cs, &mut out);
                    assert_eq!(out, expected, "4lane forced small k=8 n={}", l.len());
                }
            }
        }

        // Verify k=16 uniform + Theorem 4 adaptive (k=4->{4,8} and k=8->{8,16}).
        build_layer_u128_k16(&mut sq);
        map16.build_from_layer(&sq.cur128, &sq.base, orig_ptr, 1, &mut sq.guards);
        consume_move16_1lane(&map16, &mut out);
        assert_eq!(out, expected, "1lane k=16 n={}", l.len());

        build_layer_u64_to_depth(&mut sq, 4);
        map16.build_adaptive_from_u64(
            &sq.cur64,
            &sq.base,
            2,
            orig_ptr,
            1,
            &mut sq.src_off,
            &mut sq.b_deg,
            &mut sq.img_off,
            &mut sq.guards,
        );
        consume_move16_1lane(&map16, &mut out);
        assert_eq!(out, expected, "1lane adapt(4,8) tau=2 n={}", l.len());
    }

    fn build_forced_multilane_map8(
        map: &mut MoveMap8,
        layer: &BandLayerU64,
        base: &BaseRuns,
        orig_ptr: u32,
        n_anchors: usize,
        guards: &mut Vec<GuardEntry>,
    ) {
        map.k = layer.k;
        map.n = layer.n;
        map.bands.clear();
        map.anchors = select_anchors(layer.n, orig_ptr, n_anchors);
        map.anchor_loc.clear();
        build_guards(base, &map.anchors, layer.k, guards);

        let m0 = layer.m;
        let mut s_start = Vec::new();
        let mut i_start = Vec::new();
        let mut words = Vec::new();
        let mut stop_info = Vec::new();
        let mut parent_of = Vec::new();
        let mut g_idx = 0usize;
        for a in 0..m0 {
            let mut cur_s = layer.src_start[a];
            let end_s = layer.src_start[a + 1];
            let base_i = layer.img_start[a];
            let base_s = cur_s;
            let w = layer.words[a];
            while g_idx < guards.len() && guards[g_idx].row < end_s {
                let g = guards[g_idx];
                if g.row > cur_s {
                    s_start.push(cur_s);
                    i_start.push(base_i + (cur_s - base_s));
                    words.push(w);
                    stop_info.push(0);
                    parent_of.push(a as u32);
                }
                s_start.push(g.row);
                i_start.push(base_i + (g.row - base_s));
                words.push(g.word as u64);
                stop_info.push((g.emit_len as u16) | ((g.stop_anchor as u16) << 8));
                parent_of.push(a as u32);
                cur_s = g.row + 1;
                g_idx += 1;
            }
            if cur_s < end_s {
                s_start.push(cur_s);
                i_start.push(base_i + (cur_s - base_s));
                words.push(w);
                stop_info.push(0);
                parent_of.push(a as u32);
            }
        }
        s_start.push(layer.n as u32);
        let m_fin = i_start.len();
        let mut p_deg = vec![0u32; m0];
        for &pa in &parent_of {
            p_deg[pa as usize] += 1;
        }
        let mut p_off = vec![0u32; m0];
        let mut acc = 0u32;
        for &pa in &layer.pi {
            let idx = pa as usize;
            p_off[idx] = acc;
            acc += p_deg[idx];
        }
        let mut pi_fin = vec![0u32; m_fin];
        for idx in 0..m_fin {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            pi_fin[slot] = idx as u32;
        }
        map.bands.resize(m_fin, MoveBand8::default());
        let mut b = 0usize;
        for &a_u32 in &pi_fin {
            let a = a_u32 as usize;
            let d = i_start[a];
            while b + 1 < m_fin && s_start[b + 1] <= d {
                b += 1;
            }
            let st = stop_info[a];
            let nav = if st != 0 {
                pack_stop_nav((st & 0xFF) as u8, (st >> 8) as u8)
            } else {
                pack_nav(s_start[a + 1] - s_start[a], d - s_start[b], b as u32, 0)
            };
            map.bands[a] = MoveBand8 {
                nav,
                word: words[a],
            };
        }
        for &anc in &map.anchors {
            let bi = s_start.partition_point(|&s| s <= anc) - 1;
            map.anchor_loc.push((bi as u32, anc - s_start[bi]));
        }
    }

    #[test]
    fn exhaustive_binary_n1_to_8() {
        let mut checked = 0usize;
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for orig_ptr in 0..n as u32 {
                    verify_all_modes(&l, orig_ptr, true);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 3586); // sum_{n=1..8} n * 2^n = 3586 across 510 binary strings
    }

    #[test]
    fn exhaustive_ternary_n1_to_5() {
        let mut strings = 0usize;
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut l = Vec::with_capacity(n);
                for _ in 0..n {
                    l.push((code % 3) as u8);
                    code /= 3;
                }
                verify_all_modes(&l, (code % n) as u32, true);
                strings += 1;
            }
        }
        assert_eq!(strings, 363);
    }

    #[test]
    fn seeded_multicycle_periodic_and_large_multilane() {
        let mut rng = 0x2026_1202_u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        // 1,000 seeded random multi-cycle/periodic L (n in 1..=256)
        for case in 0..1000 {
            let n = 1 + (next() as usize % 256);
            let alpha = match case % 4 {
                0 => 2,
                1 => 4,
                2 => 16,
                _ => 256,
            };
            let mut l = Vec::with_capacity(n);
            if case % 5 == 0 {
                // Periodic
                let p = 1 + (next() as usize % 8);
                let pat: Vec<u8> = (0..p).map(|_| (next() % alpha) as u8).collect();
                for i in 0..n {
                    l.push(pat[i % p]);
                }
            } else {
                for _ in 0..n {
                    l.push((next() % alpha) as u8);
                }
            }
            let orig = (next() as usize % n) as u32;
            verify_all_modes(&l, orig, case < 200);
        }

        // Larger multi-lane checks (n = 4096..9000, including gcd(n, 16) in {1, 2, 4, 8, 16})
        let mut sq = SquareScratch::default();
        let mut map8 = MoveMap8::default();
        let mut map16 = MoveMap16::default();
        let mut cs = ConsumerScratch::default();
        let mut out = Vec::new();
        for &n in &[4096usize, 4097, 4100, 4104, 8192, 8193] {
            let mut l = Vec::with_capacity(n);
            while l.len() < n {
                let b = (next() % 16) as u8;
                let rl = 1 + (next() as usize % 20);
                let take = rl.min(n - l.len());
                l.resize(l.len() + take, b);
            }
            let orig = (next() as usize % n) as u32;
            let expected = oracle_walk(&l, orig);
            sq.base.build_from_l(&l);

            build_layer_u64_to_depth(&mut sq, 8);
            map8.build_from_layer(&sq.cur64, &sq.base, orig, 16, 0, &mut sq.guards);
            consume_move8_multilane::<4>(&map8, &mut cs, &mut out);
            assert_eq!(out, expected, "4lane k=8 n={n}");
            consume_move8_multilane::<8>(&map8, &mut cs, &mut out);
            assert_eq!(out, expected, "8lane k=8 n={n}");

            map8.build_from_layer(&sq.cur64, &sq.base, orig, 16, 4, &mut sq.guards);
            consume_move8_multilane::<4>(&map8, &mut cs, &mut out);
            assert_eq!(out, expected, "4lane k=8 d=4 n={n}");

            build_layer_u128_k16(&mut sq);
            map16.build_from_layer(&sq.cur128, &sq.base, orig, 16, &mut sq.guards);
            consume_move16_multilane::<4>(&map16, &mut cs, &mut out);
            assert_eq!(out, expected, "4lane k=16 n={n}");

            build_layer_u64_to_depth(&mut sq, 8);
            map16.build_adaptive_from_u64(
                &sq.cur64,
                &sq.base,
                4,
                orig,
                16,
                &mut sq.src_off,
                &mut sq.b_deg,
                &mut sq.img_off,
                &mut sq.guards,
            );
            consume_move16_multilane::<4>(&map16, &mut cs, &mut out);
            assert_eq!(out, expected, "4lane adapt(8,16) tau=4 n={n}");
        }
    }
}

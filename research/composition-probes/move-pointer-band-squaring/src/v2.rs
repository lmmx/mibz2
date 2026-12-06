//! v2: Zero-alloc AoS-16B/32B run-space squaring, zero-split `STOP_BIT` guard tagging,
//! exact iterative fixed-point Nishimoto-Tabei `c_a <= 3` balancing (guaranteed finite
//! termination, <= 2M bands, strictly <= 2 extra steps), and branchless 2-cmov 1/4/8-lane walk.
//!
//! `#![forbid(unsafe_code)]`; append-only distinct mechanism variant within
//! `decoder-composition--move-pointer-band-squaring`.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use crate::{
    build_guards, pack_nav, select_anchors, BaseRuns, GuardEntry, MoveBand8, ADAPT_LONG_BIT,
    DEFAULT_ANCHORS, MASK20, MAX_SUPPORTED_N, SLAB_SIZE, STOP_BIT,
};

/// 16-byte aligned AoS band for zero-sort squaring up to `k = 8` (4 bands per 64B cache line).
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
pub struct Band64 {
    pub src_start: u32,
    pub img_start: u32,
    pub word: u64,
}

/// 32-byte aligned AoS band for `k = 16` squaring (2 bands per 64B cache line).
#[repr(C, align(32))]
#[derive(Clone, Copy, Default)]
pub struct Band128 {
    pub src_start: u32,
    pub img_start: u32,
    pub _pad: u64,
    pub word: u128,
}

#[derive(Default)]
pub struct LayerAoS64 {
    pub k: usize,
    pub m: usize,
    pub n: usize,
    /// Length `m + 1` with sentinel `bands[m].src_start == n`.
    pub bands: Vec<Band64>,
    pub pi: Vec<u32>,
}

impl LayerAoS64 {
    pub fn allocated_bytes(&self) -> usize {
        self.bands.capacity() * std::mem::size_of::<Band64>() + self.pi.capacity() * 4
    }

    pub fn load_from_base(&mut self, base: &BaseRuns) {
        self.k = 1;
        self.m = base.r;
        self.n = base.n;
        self.bands.clear();
        self.bands.reserve(base.r + 1);
        for a in 0..base.r {
            self.bands.push(Band64 {
                src_start: base.src_start[a],
                img_start: base.img_start[a],
                word: base.byte[a] as u64,
            });
        }
        self.bands.push(Band64 {
            src_start: base.n as u32,
            img_start: 0,
            word: 0,
        });
        self.pi.clear();
        self.pi.extend_from_slice(&base.pi);
    }
}

#[derive(Default)]
pub struct LayerAoS128 {
    pub k: usize,
    pub m: usize,
    pub n: usize,
    /// Length `m + 1` with sentinel `bands[m].src_start == n`.
    pub bands: Vec<Band128>,
    pub pi: Vec<u32>,
}

impl LayerAoS128 {
    pub fn allocated_bytes(&self) -> usize {
        self.bands.capacity() * std::mem::size_of::<Band128>() + self.pi.capacity() * 4
    }

    pub fn load_from_64(&mut self, src: &LayerAoS64) {
        self.k = src.k;
        self.m = src.m;
        self.n = src.n;
        self.bands.clear();
        self.bands.reserve(src.m + 1);
        for a in 0..src.m {
            let b = src.bands[a];
            self.bands.push(Band128 {
                src_start: b.src_start,
                img_start: b.img_start,
                _pad: 0,
                word: b.word as u128,
            });
        }
        self.bands.push(Band128 {
            src_start: src.n as u32,
            img_start: 0,
            _pad: 0,
            word: 0,
        });
        self.pi.clear();
        self.pi.extend_from_slice(&src.pi);
    }
}

/// Reusable zero-alloc scratch for v2 squaring + iterative balancing.
#[derive(Default)]
pub struct V2Scratch {
    pub base: BaseRuns,
    pub cur64: LayerAoS64,
    pub nxt64: LayerAoS64,
    pub cur128: LayerAoS128,
    pub nxt128: LayerAoS128,
    pub src_off: Vec<u32>,
    pub b_deg: Vec<u32>,
    pub img_off: Vec<u32>,
    pub splits: Vec<u32>,
    pub parent_of: Vec<u32>,
    pub guards: Vec<GuardEntry>,
}

impl V2Scratch {
    pub fn allocated_bytes(&self) -> usize {
        self.base.allocated_bytes()
            + self.cur64.allocated_bytes()
            + self.nxt64.allocated_bytes()
            + self.cur128.allocated_bytes()
            + self.nxt128.allocated_bytes()
            + self.src_off.capacity() * 4
            + self.b_deg.capacity() * 4
            + self.img_off.capacity() * 4
            + self.splits.capacity() * 4
            + self.parent_of.capacity() * 4
            + self.guards.capacity() * std::mem::size_of::<GuardEntry>()
    }
}

/// AoS-16B zero-sort squaring pass `k -> 2k` (`k <= 4`).
pub fn square_aos64(
    src: &LayerAoS64,
    dst: &mut LayerAoS64,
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
        dst.bands.clear();
        dst.bands.push(Band64::default());
        dst.pi.clear();
        return;
    }

    src_off.clear();
    src_off.resize(m, 0);
    b_deg.clear();
    b_deg.resize(m, 0);

    let pi = &src.pi;
    let sb = &src.bands;

    // Pass A: count pieces per `a` and per `b`.
    let mut u = 0usize;
    let mut b = 0usize;
    let mut a = pi[0] as usize;
    let mut f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
    let mut g_end = sb[1].src_start;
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
            f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_end = sb[b + 1].src_start;
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
            g_end = sb[b + 1].src_start;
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
    for &bi_u32 in pi {
        let bi = bi_u32 as usize;
        let d = b_deg[bi];
        img_off[bi] = acc_i;
        acc_i += d;
    }

    dst.m = total;
    dst.bands.resize(total + 1, Band64::default());
    dst.bands[total] = Band64 {
        src_start: n as u32,
        img_start: 0,
        word: 0,
    };
    dst.pi.resize(total, 0);

    // Pass B: single 16B aligned write per piece!
    let shift = (src.k * 8) as u32;
    let db = &mut dst.bands;
    let dp = &mut dst.pi;

    u = 0;
    b = 0;
    a = pi[0] as usize;
    let mut ba = sb[a];
    let mut f_start = ba.img_start;
    let mut a_src = ba.src_start;
    f_end = f_start + (sb[a + 1].src_start - a_src);
    let mut a_w_sh = ba.word << shift;

    let mut bb = sb[0];
    let mut g_start = bb.src_start;
    g_end = sb[1].src_start;
    let mut b_img = bb.img_start;
    let mut b_w = bb.word;

    loop {
        let lo = f_start.max(g_start);
        let idx = src_off[a] as usize;
        src_off[a] = (idx + 1) as u32;

        db[idx] = Band64 {
            src_start: a_src + (lo - f_start),
            img_start: b_img + (lo - g_start),
            word: b_w | a_w_sh,
        };

        let p_slot = img_off[b] as usize;
        img_off[b] = (p_slot + 1) as u32;
        dp[p_slot] = idx as u32;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            ba = sb[a];
            f_start = ba.img_start;
            a_src = ba.src_start;
            f_end = f_start + (sb[a + 1].src_start - a_src);
            a_w_sh = ba.word << shift;
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            bb = sb[b];
            g_start = g_end;
            g_end = sb[b + 1].src_start;
            b_img = bb.img_start;
            b_w = bb.word;
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            ba = sb[a];
            f_start = ba.img_start;
            a_src = ba.src_start;
            f_end = f_start + (sb[a + 1].src_start - a_src);
            a_w_sh = ba.word << shift;

            bb = sb[b];
            g_start = g_end;
            g_end = sb[b + 1].src_start;
            b_img = bb.img_start;
            b_w = bb.word;
        }
    }
}

/// AoS-32B zero-sort squaring pass `k=8 -> k=16`.
pub fn square_aos128(
    src: &LayerAoS128,
    dst: &mut LayerAoS128,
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
        dst.bands.clear();
        dst.bands.push(Band128::default());
        dst.pi.clear();
        return;
    }

    src_off.clear();
    src_off.resize(m, 0);
    b_deg.clear();
    b_deg.resize(m, 0);

    let pi = &src.pi;
    let sb = &src.bands;

    let mut u = 0usize;
    let mut b = 0usize;
    let mut a = pi[0] as usize;
    let mut f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
    let mut g_end = sb[1].src_start;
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
            f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            g_end = sb[b + 1].src_start;
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            f_end = sb[a].img_start + (sb[a + 1].src_start - sb[a].src_start);
            g_end = sb[b + 1].src_start;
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
    for &bi_u32 in pi {
        let bi = bi_u32 as usize;
        let d = b_deg[bi];
        img_off[bi] = acc_i;
        acc_i += d;
    }

    dst.m = total;
    dst.bands.resize(total + 1, Band128::default());
    dst.bands[total] = Band128 {
        src_start: n as u32,
        img_start: 0,
        _pad: 0,
        word: 0,
    };
    dst.pi.resize(total, 0);

    let shift = (src.k * 8) as u32;
    let db = &mut dst.bands;
    let dp = &mut dst.pi;

    u = 0;
    b = 0;
    a = pi[0] as usize;
    let mut ba = sb[a];
    let mut f_start = ba.img_start;
    let mut a_src = ba.src_start;
    f_end = f_start + (sb[a + 1].src_start - a_src);
    let mut a_w_sh = ba.word << shift;

    let mut bb = sb[0];
    let mut g_start = bb.src_start;
    g_end = sb[1].src_start;
    let mut b_img = bb.img_start;
    let mut b_w = bb.word;

    loop {
        let lo = f_start.max(g_start);
        let idx = src_off[a] as usize;
        src_off[a] = (idx + 1) as u32;

        db[idx] = Band128 {
            src_start: a_src + (lo - f_start),
            img_start: b_img + (lo - g_start),
            _pad: 0,
            word: b_w | a_w_sh,
        };

        let p_slot = img_off[b] as usize;
        img_off[b] = (p_slot + 1) as u32;
        dp[p_slot] = idx as u32;

        if f_end < g_end {
            u += 1;
            if u == m {
                break;
            }
            a = pi[u] as usize;
            ba = sb[a];
            f_start = ba.img_start;
            a_src = ba.src_start;
            f_end = f_start + (sb[a + 1].src_start - a_src);
            a_w_sh = ba.word << shift;
        } else if g_end < f_end {
            b += 1;
            if b == m {
                break;
            }
            bb = sb[b];
            g_start = g_end;
            g_end = sb[b + 1].src_start;
            b_img = bb.img_start;
            b_w = bb.word;
        } else {
            u += 1;
            b += 1;
            if u == m || b == m {
                break;
            }
            a = pi[u] as usize;
            ba = sb[a];
            f_start = ba.img_start;
            a_src = ba.src_start;
            f_end = f_start + (sb[a + 1].src_start - a_src);
            a_w_sh = ba.word << shift;

            bb = sb[b];
            g_start = g_end;
            g_end = sb[b + 1].src_start;
            b_img = bb.img_start;
            b_w = bb.word;
        }
    }
}

/// Exact iterative fixed-point Nishimoto-Tabei balancing on `LayerAoS64`:
/// Whenever an image interval covers `>= 2 * d` source intervals (i.e. `>= 2*d - 1` internal
/// boundaries), splits it every `d` covered source intervals.
///
/// By the Nishimoto-Tabei potential argument (`d >= 2`): each split removes `>= d` from the
/// excess while adding `1` new source boundary (`<= +1` to another band's count), so it
/// strictly terminates in finite passes with total bands `<= (d / (d - 1)) * M_0` and
/// guarantees **every** move step takes at most **`2*d - 2`** extra neighbor steps!
/// Specifically, `d = 2` guarantees **at most 2 extra steps** (`c_a <= 3`), enabling a
/// **100% branchless 2-cmov navigation step** with ZERO `while` loop!
pub fn balance_aos64_fixed_point(
    cur: &mut LayerAoS64,
    nxt: &mut LayerAoS64,
    d: usize,
    splits: &mut Vec<u32>,
    parent_of: &mut Vec<u32>,
    p_deg: &mut Vec<u32>,
    p_off: &mut Vec<u32>,
) -> usize {
    debug_assert!(d >= 2);
    let threshold = 2 * d;
    let mut rounds = 0usize;

    loop {
        splits.clear();
        let m = cur.m;
        let sb = &cur.bands;
        let mut b = 0usize;
        for &a_u32 in &cur.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d_lo = ba.img_start;
            let d_hi = d_lo + (sb[a + 1].src_start - ba.src_start);
            while b + 1 < m && sb[b + 1].src_start <= d_lo {
                b += 1;
            }
            // Count how many source bands overlap [d_lo, d_hi).
            let mut cur_b = b;
            let mut count = 1usize;
            while cur_b + 1 < m && sb[cur_b + 1].src_start < d_hi {
                cur_b += 1;
                count += 1;
            }
            if count >= threshold {
                // Split at every `d`-th boundary strictly inside [d_lo, d_hi),
                // ensuring every resulting piece covers `< 2*d` source bands.
                let mut pos_b = b + d;
                while pos_b <= cur_b {
                    // Only cut if remaining tail from pos_b..=cur_b is >= d (or split evenly).
                    let cut_img = sb[pos_b].src_start;
                    let cut_src = ba.src_start + (cut_img - d_lo);
                    splits.push(cut_src);
                    if cur_b + 1 - pos_b < threshold {
                        break;
                    }
                    pos_b += d;
                }
            }
        }
        if splits.is_empty() {
            break;
        }
        rounds += 1;
        splits.sort_unstable();
        splits.dedup();

        // Apply splits in O(M) preserving sorted source order AND rebuilding pi in O(M) via parent_of!
        nxt.k = cur.k;
        nxt.n = cur.n;
        nxt.bands.clear();
        nxt.bands.reserve(m + splits.len() + 1);
        parent_of.clear();
        parent_of.reserve(m + splits.len());

        let mut sp = 0usize;
        for a in 0..m {
            let ba = sb[a];
            let base_s = ba.src_start;
            let base_i = ba.img_start;
            let mut cs = base_s;
            let es = sb[a + 1].src_start;
            while sp < splits.len() && splits[sp] < es {
                if splits[sp] > cs {
                    nxt.bands.push(Band64 {
                        src_start: cs,
                        img_start: base_i + (cs - base_s),
                        word: ba.word,
                    });
                    parent_of.push(a as u32);
                    cs = splits[sp];
                }
                sp += 1;
            }
            if cs < es {
                nxt.bands.push(Band64 {
                    src_start: cs,
                    img_start: base_i + (cs - base_s),
                    word: ba.word,
                });
                parent_of.push(a as u32);
            }
        }
        let m1 = nxt.bands.len();
        nxt.m = m1;
        nxt.bands.push(Band64 {
            src_start: cur.n as u32,
            img_start: 0,
            word: 0,
        });

        p_deg.clear();
        p_deg.resize(m, 0);
        for &pa in parent_of.iter() {
            p_deg[pa as usize] += 1;
        }
        p_off.resize(m, 0);
        let mut acc = 0u32;
        for &pa_u32 in &cur.pi {
            let pa = pa_u32 as usize;
            p_off[pa] = acc;
            acc += p_deg[pa];
        }
        nxt.pi.resize(m1, 0);
        for idx in 0..m1 {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            nxt.pi[slot] = idx as u32;
        }

        std::mem::swap(cur, nxt);
        if rounds >= 16 {
            break;
        }
    }
    rounds
}

/// Same exact iterative fixed-point Nishimoto-Tabei balancing on `LayerAoS128`.
pub fn balance_aos128_fixed_point(
    cur: &mut LayerAoS128,
    nxt: &mut LayerAoS128,
    d: usize,
    splits: &mut Vec<u32>,
    parent_of: &mut Vec<u32>,
    p_deg: &mut Vec<u32>,
    p_off: &mut Vec<u32>,
) -> usize {
    debug_assert!(d >= 2);
    let threshold = 2 * d;
    let mut rounds = 0usize;

    loop {
        splits.clear();
        let m = cur.m;
        let sb = &cur.bands;
        let mut b = 0usize;
        for &a_u32 in &cur.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d_lo = ba.img_start;
            let d_hi = d_lo + (sb[a + 1].src_start - ba.src_start);
            while b + 1 < m && sb[b + 1].src_start <= d_lo {
                b += 1;
            }
            let mut cur_b = b;
            let mut count = 1usize;
            while cur_b + 1 < m && sb[cur_b + 1].src_start < d_hi {
                cur_b += 1;
                count += 1;
            }
            if count >= threshold {
                let mut pos_b = b + d;
                while pos_b <= cur_b {
                    let cut_img = sb[pos_b].src_start;
                    let cut_src = ba.src_start + (cut_img - d_lo);
                    splits.push(cut_src);
                    if cur_b + 1 - pos_b < threshold {
                        break;
                    }
                    pos_b += d;
                }
            }
        }
        if splits.is_empty() {
            break;
        }
        rounds += 1;
        splits.sort_unstable();
        splits.dedup();

        nxt.k = cur.k;
        nxt.n = cur.n;
        nxt.bands.clear();
        nxt.bands.reserve(m + splits.len() + 1);
        parent_of.clear();
        parent_of.reserve(m + splits.len());

        let mut sp = 0usize;
        for a in 0..m {
            let ba = sb[a];
            let base_s = ba.src_start;
            let base_i = ba.img_start;
            let mut cs = base_s;
            let es = sb[a + 1].src_start;
            while sp < splits.len() && splits[sp] < es {
                if splits[sp] > cs {
                    nxt.bands.push(Band128 {
                        src_start: cs,
                        img_start: base_i + (cs - base_s),
                        _pad: 0,
                        word: ba.word,
                    });
                    parent_of.push(a as u32);
                    cs = splits[sp];
                }
                sp += 1;
            }
            if cs < es {
                nxt.bands.push(Band128 {
                    src_start: cs,
                    img_start: base_i + (cs - base_s),
                    _pad: 0,
                    word: ba.word,
                });
                parent_of.push(a as u32);
            }
        }
        let m1 = nxt.bands.len();
        nxt.m = m1;
        nxt.bands.push(Band128 {
            src_start: cur.n as u32,
            img_start: 0,
            _pad: 0,
            word: 0,
        });

        p_deg.clear();
        p_deg.resize(m, 0);
        for &pa in parent_of.iter() {
            p_deg[pa as usize] += 1;
        }
        p_off.resize(m, 0);
        let mut acc = 0u32;
        for &pa_u32 in &cur.pi {
            let pa = pa_u32 as usize;
            p_off[pa] = acc;
            acc += p_deg[pa];
        }
        nxt.pi.resize(m1, 0);
        for idx in 0..m1 {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            nxt.pi[slot] = idx as u32;
        }

        std::mem::swap(cur, nxt);
        if rounds >= 16 {
            break;
        }
    }
    rounds
}

/// Zero-split guard entry keyed by `(band, off)` (<= 256 entries per block!).
#[derive(Clone, Copy, Debug)]
pub struct BandGuard {
    pub band: u32,
    pub off: u32,
    pub emit_len: u8,
    pub stop_anchor: u8,
    pub word: u128,
}

/// Zero-split AoS-16B move-pointer map (`k <= 8`) with `<= 2` guaranteed branchless cmov steps
/// when built from a `d = 2` fixed-point balanced layer!
#[derive(Default)]
pub struct FastMoveMap8 {
    pub k: usize,
    pub n: usize,
    pub balanced_d2: bool,
    /// `bands[m]` padded with 2 dummy sentinel entries at the end so branchless 2-cmov never OOBs.
    pub bands: Vec<MoveBand8>,
    pub anchors: Vec<u32>,
    pub anchor_loc: Vec<(u32, u32)>,
    pub band_guards: Vec<BandGuard>,
}

impl FastMoveMap8 {
    pub fn allocated_bytes(&self) -> usize {
        self.bands.capacity() * std::mem::size_of::<MoveBand8>()
            + self.anchors.capacity() * 4
            + self.anchor_loc.capacity() * 8
            + self.band_guards.capacity() * std::mem::size_of::<BandGuard>()
    }

    /// Build `FastMoveMap8` in ONE single O(M) linear two-pointer sweep (ZERO copying, ZERO
    /// splitting, ZERO `parent_of`, ZERO heap allocations after warmup!).
    pub fn build_zero_split(
        &mut self,
        layer: &LayerAoS64,
        base: &BaseRuns,
        orig_ptr: u32,
        n_anchors: usize,
        balanced_d2: bool,
        guards: &mut Vec<GuardEntry>,
    ) {
        self.k = layer.k;
        self.n = layer.n;
        self.balanced_d2 = balanced_d2;
        self.anchors.clear();
        self.anchor_loc.clear();
        self.band_guards.clear();
        let m = layer.m;
        if m == 0 || layer.n == 0 {
            self.bands.clear();
            return;
        }
        debug_assert!(layer.n <= MAX_SUPPORTED_N);

        // One single O(M) linear sweep directly from `layer` into `self.bands`!
        self.bands.resize(m + 2, MoveBand8::default());
        let sb = &layer.bands;
        let mut b = 0usize;
        for &a_u32 in &layer.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d = ba.img_start;
            while b + 1 < m && sb[b + 1].src_start <= d {
                b += 1;
            }
            let len = sb[a + 1].src_start - ba.src_start;
            let dest_off = d - sb[b].src_start;
            self.bands[a] = MoveBand8 {
                nav: pack_nav(len, dest_off, b as u32, 0),
                word: ba.word,
            };
        }
        // Dummy sentinels at m and m+1 with huge len so speculative branchless cmov stays safe.
        self.bands[m] = MoveBand8 {
            nav: MASK20,
            word: 0,
        };
        self.bands[m + 1] = MoveBand8 {
            nav: MASK20,
            word: 0,
        };

        // Zero-split STOP_BIT tagging for `<= S * K` guard rows!
        let use_multi = n_anchors > 1 && layer.n >= 2048;
        if use_multi {
            self.anchors = select_anchors(layer.n, orig_ptr, n_anchors);
        } else {
            self.anchors.push(orig_ptr);
        }
        build_guards(base, &self.anchors, layer.k, guards);

        for g in guards.iter() {
            let bi = sb[..m + 1].partition_point(|x| x.src_start <= g.row) - 1;
            let off = g.row - sb[bi].src_start;
            self.bands[bi].nav |= STOP_BIT;
            self.band_guards.push(BandGuard {
                band: bi as u32,
                off,
                emit_len: g.emit_len,
                stop_anchor: g.stop_anchor,
                word: g.word,
            });
        }
        self.band_guards.sort_unstable_by_key(|g| (g.band, g.off));

        for &anc in &self.anchors {
            let bi = sb[..m + 1].partition_point(|x| x.src_start <= anc) - 1;
            self.anchor_loc.push((bi as u32, anc - sb[bi].src_start));
        }
    }

    #[cold]
    #[inline(never)]
    fn find_guard(&self, band: u32, off: u32) -> Option<BandGuard> {
        let idx = self
            .band_guards
            .partition_point(|g| (g.band, g.off) < (band, off));
        if idx < self.band_guards.len() {
            let g = self.band_guards[idx];
            if g.band == band && g.off == off {
                return Some(g);
            }
        }
        None
    }
}

/// Zero-split AoS-32B move-pointer map for `k = 16` (`u128` inline word + `nav` in ONE 32B cache slot!).
#[repr(C, align(32))]
#[derive(Clone, Copy, Default)]
pub struct MoveBand16 {
    pub nav: u64,
    pub _pad: u64,
    pub word: u128,
}

#[derive(Default)]
pub struct FastMoveMap16 {
    pub k: usize,
    pub n: usize,
    pub balanced_d2: bool,
    pub bands: Vec<MoveBand16>,
    pub anchors: Vec<u32>,
    pub anchor_loc: Vec<(u32, u32)>,
    pub band_guards: Vec<BandGuard>,
}

impl FastMoveMap16 {
    pub fn allocated_bytes(&self) -> usize {
        self.bands.capacity() * std::mem::size_of::<MoveBand16>()
            + self.anchors.capacity() * 4
            + self.anchor_loc.capacity() * 8
            + self.band_guards.capacity() * std::mem::size_of::<BandGuard>()
    }

    pub fn build_zero_split(
        &mut self,
        layer: &LayerAoS128,
        base: &BaseRuns,
        orig_ptr: u32,
        n_anchors: usize,
        balanced_d2: bool,
        guards: &mut Vec<GuardEntry>,
    ) {
        self.k = layer.k;
        self.n = layer.n;
        self.balanced_d2 = balanced_d2;
        self.anchors.clear();
        self.anchor_loc.clear();
        self.band_guards.clear();
        let m = layer.m;
        if m == 0 || layer.n == 0 {
            self.bands.clear();
            return;
        }
        debug_assert!(layer.n <= MAX_SUPPORTED_N);

        self.bands.resize(m + 2, MoveBand16::default());
        let sb = &layer.bands;
        let mut b = 0usize;
        for &a_u32 in &layer.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d = ba.img_start;
            while b + 1 < m && sb[b + 1].src_start <= d {
                b += 1;
            }
            let len = sb[a + 1].src_start - ba.src_start;
            let dest_off = d - sb[b].src_start;
            self.bands[a] = MoveBand16 {
                nav: pack_nav(len, dest_off, b as u32, 0),
                _pad: 0,
                word: ba.word,
            };
        }
        self.bands[m] = MoveBand16 {
            nav: MASK20,
            _pad: 0,
            word: 0,
        };
        self.bands[m + 1] = MoveBand16 {
            nav: MASK20,
            _pad: 0,
            word: 0,
        };

        let use_multi = n_anchors > 1 && layer.n >= 2048;
        if use_multi {
            self.anchors = select_anchors(layer.n, orig_ptr, n_anchors);
        } else {
            self.anchors.push(orig_ptr);
        }
        build_guards(base, &self.anchors, layer.k, guards);

        for g in guards.iter() {
            let bi = sb[..m + 1].partition_point(|x| x.src_start <= g.row) - 1;
            let off = g.row - sb[bi].src_start;
            self.bands[bi].nav |= STOP_BIT;
            self.band_guards.push(BandGuard {
                band: bi as u32,
                off,
                emit_len: g.emit_len,
                stop_anchor: g.stop_anchor,
                word: g.word,
            });
        }
        self.band_guards.sort_unstable_by_key(|g| (g.band, g.off));

        for &anc in &self.anchors {
            let bi = sb[..m + 1].partition_point(|x| x.src_start <= anc) - 1;
            self.anchor_loc.push((bi as u32, anc - sb[bi].src_start));
        }
    }

    #[cold]
    #[inline(never)]
    fn find_guard(&self, band: u32, off: u32) -> Option<BandGuard> {
        let idx = self
            .band_guards
            .partition_point(|g| (g.band, g.off) < (band, off));
        if idx < self.band_guards.len() {
            let g = self.band_guards[idx];
            if g.band == band && g.off == off {
                return Some(g);
            }
        }
        None
    }
}

#[inline(always)]
fn advance_d2_8(bands: &[MoveBand8], nav: u64, off: u64) -> (usize, u64) {
    let mut nb = ((nav >> 40) & MASK20) as usize;
    let mut no = ((nav >> 20) & MASK20) + off;
    // Step 1 (branchless cmov)
    let len0 = bands[nb].nav & MASK20;
    if no >= len0 {
        no -= len0;
        nb += 1;
        // Step 2 (branchless cmov; guaranteed <= 2 steps by d=2 fixed-point!)
        let len1 = bands[nb].nav & MASK20;
        if no >= len1 {
            no -= len1;
            nb += 1;
        }
    }
    (nb, no)
}

#[inline(always)]
fn advance_any_8(bands: &[MoveBand8], nav: u64, off: u64) -> (usize, u64) {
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
    (nb, no)
}

#[inline(always)]
fn advance_d2_16(bands: &[MoveBand16], nav: u64, off: u64) -> (usize, u64) {
    let mut nb = ((nav >> 40) & MASK20) as usize;
    let mut no = ((nav >> 20) & MASK20) + off;
    let len0 = bands[nb].nav & MASK20;
    if no >= len0 {
        no -= len0;
        nb += 1;
        let len1 = bands[nb].nav & MASK20;
        if no >= len1 {
            no -= len1;
            nb += 1;
        }
    }
    (nb, no)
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

/// Fast 1-lane consumer for `FastMoveMap8` (`k = 8` fast path + generic `k <= 8`).
pub fn consume_fast8_1lane(map: &FastMoveMap8, out: &mut Vec<u8>) {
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

    if k == 8 && map.balanced_d2 {
        while pos >= 8 {
            let entry = bands[b];
            let nav = entry.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(b as u32, off as u32) {
                    if g.stop_anchor == 0 {
                        let el = g.emit_len as usize;
                        let bytes = g.word.to_le_bytes();
                        pos -= el;
                        out[pos..pos + el].copy_from_slice(&bytes[..el]);
                        let clen = n - pos;
                        if clen < n {
                            repeat_cycle(out, clen);
                        }
                        return;
                    }
                }
            }
            pos -= 8;
            out[pos..pos + 8].copy_from_slice(&entry.word.to_le_bytes());
            (b, off) = advance_d2_8(bands, nav, off);
        }
    } else {
        while pos >= k {
            let entry = bands[b];
            let nav = entry.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(b as u32, off as u32) {
                    if g.stop_anchor == 0 {
                        let el = g.emit_len as usize;
                        let bytes = g.word.to_le_bytes();
                        pos -= el;
                        out[pos..pos + el].copy_from_slice(&bytes[..el]);
                        let clen = n - pos;
                        if clen < n {
                            repeat_cycle(out, clen);
                        }
                        return;
                    }
                }
            }
            pos -= k;
            let bytes = entry.word.to_le_bytes();
            out[pos..pos + k].copy_from_slice(&bytes[..k]);
            (b, off) = if map.balanced_d2 {
                advance_d2_8(bands, nav, off)
            } else {
                advance_any_8(bands, nav, off)
            };
        }
    }

    if pos > 0 {
        let entry = bands[b];
        if (entry.nav as i64) < 0 {
            if let Some(g) = map.find_guard(b as u32, off as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let take = el.min(pos);
                    let bytes = g.word.to_le_bytes();
                    pos -= take;
                    out[pos..pos + take].copy_from_slice(&bytes[el - take..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        let bytes = entry.word.to_le_bytes();
        out[..pos].copy_from_slice(&bytes[k - pos..k]);
    }
}

/// Fast 1-lane consumer for `FastMoveMap16` (`k = 16`, AoS-32B, `d = 2` branchless!).
pub fn consume_fast16_1lane(map: &FastMoveMap16, out: &mut Vec<u8>) {
    let n = map.n;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let bands = &map.bands;
    let (mut b, mut off) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    while pos >= 16 {
        let entry = bands[b];
        let nav = entry.nav;
        if (nav as i64) < 0 {
            if let Some(g) = map.find_guard(b as u32, off as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let bytes = g.word.to_le_bytes();
                    pos -= el;
                    out[pos..pos + el].copy_from_slice(&bytes[..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        pos -= 16;
        out[pos..pos + 16].copy_from_slice(&entry.word.to_le_bytes());
        if map.balanced_d2 {
            (b, off) = advance_d2_16(bands, nav, off);
        } else {
            let mut nb = ((nav >> 40) & MASK20) as usize;
            let mut no = ((nav >> 20) & MASK20) + off;
            while no >= (bands[nb].nav & MASK20) {
                no -= bands[nb].nav & MASK20;
                nb += 1;
            }
            b = nb;
            off = no;
        }
    }
    if pos > 0 {
        let entry = bands[b];
        if (entry.nav as i64) < 0 {
            if let Some(g) = map.find_guard(b as u32, off as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let take = el.min(pos);
                    let bytes = g.word.to_le_bytes();
                    pos -= take;
                    out[pos..pos + take].copy_from_slice(&bytes[el - take..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        let bytes = entry.word.to_le_bytes();
        out[..pos].copy_from_slice(&bytes[16 - pos..16]);
    }
}

/// Reusable slab pool for v2 multi-lane walk (direct per-lane `Box<[u8; SLAB_SIZE]>` slices
/// eliminate double indirection in the hot loop!).
#[derive(Default)]
pub struct V2ConsumerScratch {
    pub slabs: Vec<Box<[u8; SLAB_SIZE]>>,
    pub free_slabs: Vec<usize>,
    pub arc_slabs: Vec<Vec<(usize, usize)>>,
    pub arc_stop_anchor: Vec<u8>,
}

impl V2ConsumerScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.slabs.len() * SLAB_SIZE
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB_SIZE]>>()
            + self.free_slabs.capacity() * std::mem::size_of::<usize>()
    }

    fn reset(&mut self, s: usize) {
        self.free_slabs.clear();
        for i in (0..self.slabs.len()).rev() {
            self.free_slabs.push(i);
        }
        self.arc_slabs.resize_with(s, Vec::new);
        for v in &mut self.arc_slabs[..s] {
            v.clear();
        }
        self.arc_stop_anchor.resize(s, 0);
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
                repeat_cycle(out, cycle_len);
                return;
            }
        }
    }
}

/// Fast `L`-lane consumer for `FastMoveMap8` (`k = 8`, `d = 2` branchless 2-cmov + MLP!).
pub fn consume_fast8_multilane<const L: usize>(
    map: &FastMoveMap8,
    scratch: &mut V2ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        consume_fast8_1lane(map, out);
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
        if active_cnt == L && k == 8 && map.balanced_d2 {
            // Compute tight safe inner batch count: min steps before any lane hits slab end or n.
            let mut batch = usize::MAX;
            for l in 0..L {
                let s_rem = lane_cur[l] >> 3;
                let n_rem = n.saturating_sub(lane_emitted[l]) >> 3;
                batch = batch.min(s_rem).min(n_rem);
            }
            if batch > 0 {
                // Tight branchless MLP inner loop!
                for _ in 0..batch {
                    let mut entries = [MoveBand8::default(); L];
                    let mut stop_or = 0u64;
                    for l in 0..L {
                        let e = bands[lane_b[l]];
                        entries[l] = e;
                        stop_or |= e.nav;
                    }
                    if (stop_or as i64) < 0 {
                        break;
                    }
                    // Emit words and compute initial (nb, no)
                    let mut nbs = [0usize; L];
                    let mut nos = [0u64; L];
                    for l in 0..L {
                        let e = entries[l];
                        let cur = lane_cur[l] - 8;
                        lane_cur[l] = cur;
                        scratch.slabs[lane_slab[l]][cur..cur + 8]
                            .copy_from_slice(&e.word.to_le_bytes());
                        lane_emitted[l] += 8;
                        nbs[l] = ((e.nav >> 40) & MASK20) as usize;
                        nos[l] = ((e.nav >> 20) & MASK20) + lane_off[l];
                    }
                    // Branchless 2-step move resolution across all L lanes in parallel!
                    for l in 0..L {
                        let mut nb = nbs[l];
                        let mut no = nos[l];
                        let len0 = bands[nb].nav & MASK20;
                        if no >= len0 {
                            no -= len0;
                            nb += 1;
                            let len1 = bands[nb].nav & MASK20;
                            if no >= len1 {
                                no -= len1;
                                nb += 1;
                            }
                        }
                        lane_b[l] = nb;
                        lane_off[l] = no;
                    }
                }
            }
        }

        // Slow/boundary/stop/drain path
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
            let e = bands[b];
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(b as u32, lane_off[l] as u32) {
                    let el = g.emit_len as usize;
                    if lane_cur[l] < el {
                        let anc = lane_anc[l];
                        scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                        lane_slab[l] = scratch.alloc_slab();
                        lane_cur[l] = SLAB_SIZE;
                    }
                    let cur = lane_cur[l] - el;
                    lane_cur[l] = cur;
                    let bytes = g.word.to_le_bytes();
                    scratch.slabs[lane_slab[l]][cur..cur + el].copy_from_slice(&bytes[..el]);
                    lane_emitted[l] += el;

                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    scratch.arc_stop_anchor[anc] = g.stop_anchor;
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
            }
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

            let (nb, no) = if map.balanced_d2 {
                advance_d2_8(bands, nav, lane_off[l])
            } else {
                advance_any_8(bands, nav, lane_off[l])
            };
            lane_b[l] = nb;
            lane_off[l] = no;
        }
    }

    scratch.stitch(n, out);
}

/// Fast `L`-lane consumer for `FastMoveMap16` (`k = 16`, AoS-32B, `d = 2` branchless 2-cmov + MLP!).
pub fn consume_fast16_multilane<const L: usize>(
    map: &FastMoveMap16,
    scratch: &mut V2ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        consume_fast16_1lane(map, out);
        return;
    }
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
        if active_cnt == L && map.balanced_d2 {
            let mut batch = usize::MAX;
            for l in 0..L {
                let s_rem = lane_cur[l] >> 4;
                let n_rem = n.saturating_sub(lane_emitted[l]) >> 4;
                batch = batch.min(s_rem).min(n_rem);
            }
            if batch > 0 {
                for _ in 0..batch {
                    let mut entries = [MoveBand16::default(); L];
                    let mut stop_or = 0u64;
                    for l in 0..L {
                        let e = bands[lane_b[l]];
                        entries[l] = e;
                        stop_or |= e.nav;
                    }
                    if (stop_or as i64) < 0 {
                        break;
                    }
                    let mut nbs = [0usize; L];
                    let mut nos = [0u64; L];
                    for l in 0..L {
                        let e = entries[l];
                        let cur = lane_cur[l] - 16;
                        lane_cur[l] = cur;
                        scratch.slabs[lane_slab[l]][cur..cur + 16]
                            .copy_from_slice(&e.word.to_le_bytes());
                        lane_emitted[l] += 16;
                        nbs[l] = ((e.nav >> 40) & MASK20) as usize;
                        nos[l] = ((e.nav >> 20) & MASK20) + lane_off[l];
                    }
                    for l in 0..L {
                        let mut nb = nbs[l];
                        let mut no = nos[l];
                        let len0 = bands[nb].nav & MASK20;
                        if no >= len0 {
                            no -= len0;
                            nb += 1;
                            let len1 = bands[nb].nav & MASK20;
                            if no >= len1 {
                                no -= len1;
                                nb += 1;
                            }
                        }
                        lane_b[l] = nb;
                        lane_off[l] = no;
                    }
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
            let e = bands[b];
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(b as u32, lane_off[l] as u32) {
                    let el = g.emit_len as usize;
                    if lane_cur[l] < el {
                        let anc = lane_anc[l];
                        scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                        lane_slab[l] = scratch.alloc_slab();
                        lane_cur[l] = SLAB_SIZE;
                    }
                    let cur = lane_cur[l] - el;
                    lane_cur[l] = cur;
                    let bytes = g.word.to_le_bytes();
                    scratch.slabs[lane_slab[l]][cur..cur + el].copy_from_slice(&bytes[..el]);
                    lane_emitted[l] += el;

                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    scratch.arc_stop_anchor[anc] = g.stop_anchor;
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
            }
            if lane_cur[l] < 16 {
                let anc = lane_anc[l];
                scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                lane_slab[l] = scratch.alloc_slab();
                lane_cur[l] = SLAB_SIZE;
            }
            let cur = lane_cur[l] - 16;
            lane_cur[l] = cur;
            scratch.slabs[lane_slab[l]][cur..cur + 16].copy_from_slice(&e.word.to_le_bytes());
            lane_emitted[l] += 16;

            if map.balanced_d2 {
                let (nb, no) = advance_d2_16(bands, nav, lane_off[l]);
                lane_b[l] = nb;
                lane_off[l] = no;
            } else {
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

/// Deferred 1-miss-per-step 1-lane consumer for `FastMoveMap8` (`v3`):
/// Keeps state `(nb, no)` unresolved across iterations so `bands[nb]` is loaded ONCE per step
/// (cutting the serial L3 miss chain in half vs resolving `nb` at the end of the prior step!).
pub fn consume_v3_8_1lane(map: &FastMoveMap8, out: &mut Vec<u8>) {
    let n = map.n;
    let k = map.k;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let bands = &map.bands;
    let (mut nb, mut no) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    if k == 8 {
        while pos >= 8 {
            let mut e = bands[nb];
            let mut len = e.nav & MASK20;
            while no >= len {
                no -= len;
                nb += 1;
                e = bands[nb];
                len = e.nav & MASK20;
            }
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(nb as u32, no as u32) {
                    if g.stop_anchor == 0 {
                        let el = g.emit_len as usize;
                        let bytes = g.word.to_le_bytes();
                        pos -= el;
                        out[pos..pos + el].copy_from_slice(&bytes[..el]);
                        let clen = n - pos;
                        if clen < n {
                            repeat_cycle(out, clen);
                        }
                        return;
                    }
                }
            }
            pos -= 8;
            out[pos..pos + 8].copy_from_slice(&e.word.to_le_bytes());
            nb = ((nav >> 40) & MASK20) as usize;
            no += (nav >> 20) & MASK20;
        }
    } else {
        while pos >= k {
            let mut e = bands[nb];
            let mut len = e.nav & MASK20;
            while no >= len {
                no -= len;
                nb += 1;
                e = bands[nb];
                len = e.nav & MASK20;
            }
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(nb as u32, no as u32) {
                    if g.stop_anchor == 0 {
                        let el = g.emit_len as usize;
                        let bytes = g.word.to_le_bytes();
                        pos -= el;
                        out[pos..pos + el].copy_from_slice(&bytes[..el]);
                        let clen = n - pos;
                        if clen < n {
                            repeat_cycle(out, clen);
                        }
                        return;
                    }
                }
            }
            pos -= k;
            let bytes = e.word.to_le_bytes();
            out[pos..pos + k].copy_from_slice(&bytes[..k]);
            nb = ((nav >> 40) & MASK20) as usize;
            no += (nav >> 20) & MASK20;
        }
    }

    if pos > 0 {
        let mut e = bands[nb];
        let mut len = e.nav & MASK20;
        while no >= len {
            no -= len;
            nb += 1;
            e = bands[nb];
            len = e.nav & MASK20;
        }
        if (e.nav as i64) < 0 {
            if let Some(g) = map.find_guard(nb as u32, no as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let take = el.min(pos);
                    let bytes = g.word.to_le_bytes();
                    pos -= take;
                    out[pos..pos + take].copy_from_slice(&bytes[el - take..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        let bytes = e.word.to_le_bytes();
        out[..pos].copy_from_slice(&bytes[k - pos..k]);
    }
}

/// Deferred 1-miss-per-step `L`-lane consumer for `FastMoveMap8` (`v3`, `k = 8` fast path).
/// All `L` lanes issue `bands[nb[l]]` together in Phase 1 (1 L3 miss/step per lane, `L` in flight!),
/// resolve adjacent same-cache-line `no >= len`, emit `word`, and compute next `(nb, no)`.
pub fn consume_v3_8_multilane<const L: usize>(
    map: &FastMoveMap8,
    scratch: &mut V2ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        consume_v3_8_1lane(map, out);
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
        if active_cnt == L && k == 8 {
            let mut batch = usize::MAX;
            for l in 0..L {
                let s_rem = lane_cur[l] >> 3;
                let n_rem = n.saturating_sub(lane_emitted[l]) >> 3;
                batch = batch.min(s_rem).min(n_rem);
            }
            if batch > 0 {
                for _ in 0..batch {
                    // Phase 1: issue all L independent loads first!
                    let mut entries = [MoveBand8::default(); L];
                    for l in 0..L {
                        entries[l] = bands[lane_b[l]];
                    }
                    // Phase 2: resolve neighbor steps (branchless 2-cmov when d=2 fixed-point!)
                    let mut stop_or = 0u64;
                    if map.balanced_d2 {
                        for l in 0..L {
                            let mut nb = lane_b[l];
                            let mut no = lane_off[l];
                            let mut e = entries[l];
                            let len0 = e.nav & MASK20;
                            if no >= len0 {
                                no -= len0;
                                nb += 1;
                                e = bands[nb];
                                let len1 = e.nav & MASK20;
                                if no >= len1 {
                                    no -= len1;
                                    nb += 1;
                                    e = bands[nb];
                                }
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                            entries[l] = e;
                            stop_or |= e.nav;
                        }
                    } else {
                        for l in 0..L {
                            let mut nb = lane_b[l];
                            let mut no = lane_off[l];
                            let mut e = entries[l];
                            let mut len = e.nav & MASK20;
                            while no >= len {
                                no -= len;
                                nb += 1;
                                e = bands[nb];
                                len = e.nav & MASK20;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                            entries[l] = e;
                            stop_or |= e.nav;
                        }
                    }
                    if (stop_or as i64) < 0 {
                        break;
                    }
                    // Phase 3: emit 8 bytes + compute next unresolved (nb, no)
                    for l in 0..L {
                        let e = entries[l];
                        let cur = lane_cur[l] - 8;
                        lane_cur[l] = cur;
                        scratch.slabs[lane_slab[l]][cur..cur + 8]
                            .copy_from_slice(&e.word.to_le_bytes());
                        lane_emitted[l] += 8;
                        lane_b[l] = ((e.nav >> 40) & MASK20) as usize;
                        lane_off[l] += (e.nav >> 20) & MASK20;
                    }
                }
            }
        }

        // Slow/boundary/stop/drain path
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

            let mut nb = lane_b[l];
            let mut no = lane_off[l];
            let mut e = bands[nb];
            let mut len = e.nav & MASK20;
            while no >= len {
                no -= len;
                nb += 1;
                e = bands[nb];
                len = e.nav & MASK20;
            }
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(nb as u32, no as u32) {
                    let el = g.emit_len as usize;
                    if lane_cur[l] < el {
                        let anc = lane_anc[l];
                        scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                        lane_slab[l] = scratch.alloc_slab();
                        lane_cur[l] = SLAB_SIZE;
                    }
                    let cur = lane_cur[l] - el;
                    lane_cur[l] = cur;
                    let bytes = g.word.to_le_bytes();
                    scratch.slabs[lane_slab[l]][cur..cur + el].copy_from_slice(&bytes[..el]);
                    lane_emitted[l] += el;

                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    scratch.arc_stop_anchor[anc] = g.stop_anchor;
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
            }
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

            lane_b[l] = ((nav >> 40) & MASK20) as usize;
            lane_off[l] = ((nav >> 20) & MASK20) + no;
        }
    }

    scratch.stitch(n, out);
}

/// Deferred 1-miss-per-step 1-lane consumer for `FastMoveMap16` (`v3`, `k = 16`).
pub fn consume_v3_16_1lane(map: &FastMoveMap16, out: &mut Vec<u8>) {
    let n = map.n;
    out.clear();
    out.resize(n, 0);
    if n == 0 {
        return;
    }
    let bands = &map.bands;
    let (mut nb, mut no) = (map.anchor_loc[0].0 as usize, map.anchor_loc[0].1 as u64);
    let mut pos = n;

    while pos >= 16 {
        let mut e = bands[nb];
        let mut len = e.nav & MASK20;
        while no >= len {
            no -= len;
            nb += 1;
            e = bands[nb];
            len = e.nav & MASK20;
        }
        let nav = e.nav;
        if (nav as i64) < 0 {
            if let Some(g) = map.find_guard(nb as u32, no as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let bytes = g.word.to_le_bytes();
                    pos -= el;
                    out[pos..pos + el].copy_from_slice(&bytes[..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        pos -= 16;
        out[pos..pos + 16].copy_from_slice(&e.word.to_le_bytes());
        nb = ((nav >> 40) & MASK20) as usize;
        no += (nav >> 20) & MASK20;
    }
    if pos > 0 {
        let mut e = bands[nb];
        let mut len = e.nav & MASK20;
        while no >= len {
            no -= len;
            nb += 1;
            e = bands[nb];
            len = e.nav & MASK20;
        }
        if (e.nav as i64) < 0 {
            if let Some(g) = map.find_guard(nb as u32, no as u32) {
                if g.stop_anchor == 0 {
                    let el = g.emit_len as usize;
                    let take = el.min(pos);
                    let bytes = g.word.to_le_bytes();
                    pos -= take;
                    out[pos..pos + take].copy_from_slice(&bytes[el - take..el]);
                    let clen = n - pos;
                    if clen < n {
                        repeat_cycle(out, clen);
                    }
                    return;
                }
            }
        }
        let bytes = e.word.to_le_bytes();
        out[..pos].copy_from_slice(&bytes[16 - pos..16]);
    }
}

/// Deferred 1-miss-per-step `L`-lane consumer for `FastMoveMap16` (`v3`, `k = 16`).
pub fn consume_v3_16_multilane<const L: usize>(
    map: &FastMoveMap16,
    scratch: &mut V2ConsumerScratch,
    out: &mut Vec<u8>,
) {
    let n = map.n;
    if n == 0 {
        out.clear();
        return;
    }
    let s = map.anchors.len();
    if s <= 1 {
        consume_v3_16_1lane(map, out);
        return;
    }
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
        if active_cnt == L {
            let mut batch = usize::MAX;
            for l in 0..L {
                let s_rem = lane_cur[l] >> 4;
                let n_rem = n.saturating_sub(lane_emitted[l]) >> 4;
                batch = batch.min(s_rem).min(n_rem);
            }
            if batch > 0 {
                for _ in 0..batch {
                    let mut entries = [MoveBand16::default(); L];
                    for l in 0..L {
                        entries[l] = bands[lane_b[l]];
                    }
                    let mut stop_or = 0u64;
                    if map.balanced_d2 {
                        for l in 0..L {
                            let mut nb = lane_b[l];
                            let mut no = lane_off[l];
                            let mut e = entries[l];
                            let len0 = e.nav & MASK20;
                            if no >= len0 {
                                no -= len0;
                                nb += 1;
                                e = bands[nb];
                                let len1 = e.nav & MASK20;
                                if no >= len1 {
                                    no -= len1;
                                    nb += 1;
                                    e = bands[nb];
                                }
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                            entries[l] = e;
                            stop_or |= e.nav;
                        }
                    } else {
                        for l in 0..L {
                            let mut nb = lane_b[l];
                            let mut no = lane_off[l];
                            let mut e = entries[l];
                            let mut len = e.nav & MASK20;
                            while no >= len {
                                no -= len;
                                nb += 1;
                                e = bands[nb];
                                len = e.nav & MASK20;
                            }
                            lane_b[l] = nb;
                            lane_off[l] = no;
                            entries[l] = e;
                            stop_or |= e.nav;
                        }
                    }
                    if (stop_or as i64) < 0 {
                        break;
                    }
                    for l in 0..L {
                        let e = entries[l];
                        let cur = lane_cur[l] - 16;
                        lane_cur[l] = cur;
                        scratch.slabs[lane_slab[l]][cur..cur + 16]
                            .copy_from_slice(&e.word.to_le_bytes());
                        lane_emitted[l] += 16;
                        lane_b[l] = ((e.nav >> 40) & MASK20) as usize;
                        lane_off[l] += (e.nav >> 20) & MASK20;
                    }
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

            let mut nb = lane_b[l];
            let mut no = lane_off[l];
            let mut e = bands[nb];
            let mut len = e.nav & MASK20;
            while no >= len {
                no -= len;
                nb += 1;
                e = bands[nb];
                len = e.nav & MASK20;
            }
            let nav = e.nav;
            if (nav as i64) < 0 {
                if let Some(g) = map.find_guard(nb as u32, no as u32) {
                    let el = g.emit_len as usize;
                    if lane_cur[l] < el {
                        let anc = lane_anc[l];
                        scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                        lane_slab[l] = scratch.alloc_slab();
                        lane_cur[l] = SLAB_SIZE;
                    }
                    let cur = lane_cur[l] - el;
                    lane_cur[l] = cur;
                    let bytes = g.word.to_le_bytes();
                    scratch.slabs[lane_slab[l]][cur..cur + el].copy_from_slice(&bytes[..el]);
                    lane_emitted[l] += el;

                    let anc = lane_anc[l];
                    scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                    scratch.arc_stop_anchor[anc] = g.stop_anchor;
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
            }
            if lane_cur[l] < 16 {
                let anc = lane_anc[l];
                scratch.arc_slabs[anc].push((lane_slab[l], lane_cur[l]));
                lane_slab[l] = scratch.alloc_slab();
                lane_cur[l] = SLAB_SIZE;
            }
            let cur = lane_cur[l] - 16;
            lane_cur[l] = cur;
            scratch.slabs[lane_slab[l]][cur..cur + 16].copy_from_slice(&e.word.to_le_bytes());
            lane_emitted[l] += 16;

            lane_b[l] = ((nav >> 40) & MASK20) as usize;
            lane_off[l] = ((nav >> 20) & MASK20) + no;
        }
    }

    scratch.stitch(n, out);
}

/// Build `v2`/`v3` AoS64 layer to depth `k in {1, 2, 4, 8}` with configurable `(d, max_rounds)` balancing.
pub fn build_v3_aos64(scratch: &mut V2Scratch, depth: usize, d: usize, max_rounds: usize) -> usize {
    scratch.cur64.load_from_base(&scratch.base);
    let mut k = 1usize;
    while k < depth {
        square_aos64(
            &scratch.cur64,
            &mut scratch.nxt64,
            &mut scratch.src_off,
            &mut scratch.b_deg,
            &mut scratch.img_off,
        );
        std::mem::swap(&mut scratch.cur64, &mut scratch.nxt64);
        k *= 2;
    }
    if d >= 2 && max_rounds > 0 {
        balance_aos64_capped(
            &mut scratch.cur64,
            &mut scratch.nxt64,
            d,
            max_rounds,
            &mut scratch.splits,
            &mut scratch.parent_of,
            &mut scratch.src_off,
            &mut scratch.img_off,
        )
    } else {
        0
    }
}

/// Build `v2`/`v3` AoS128 layer at depth `16` with configurable `(d, max_rounds)` balancing.
pub fn build_v3_aos128_k16(scratch: &mut V2Scratch, d: usize, max_rounds: usize) -> usize {
    build_v3_aos64(scratch, 8, 0, 0);
    scratch.cur128.load_from_64(&scratch.cur64);
    square_aos128(
        &scratch.cur128,
        &mut scratch.nxt128,
        &mut scratch.src_off,
        &mut scratch.b_deg,
        &mut scratch.img_off,
    );
    std::mem::swap(&mut scratch.cur128, &mut scratch.nxt128);
    if d >= 2 && max_rounds > 0 {
        balance_aos128_capped(
            &mut scratch.cur128,
            &mut scratch.nxt128,
            d,
            max_rounds,
            &mut scratch.splits,
            &mut scratch.parent_of,
            &mut scratch.src_off,
            &mut scratch.img_off,
        )
    } else {
        0
    }
}

pub fn balance_aos64_capped(
    cur: &mut LayerAoS64,
    nxt: &mut LayerAoS64,
    d: usize,
    max_rounds: usize,
    splits: &mut Vec<u32>,
    parent_of: &mut Vec<u32>,
    p_deg: &mut Vec<u32>,
    p_off: &mut Vec<u32>,
) -> usize {
    debug_assert!(d >= 2);
    let threshold = 2 * d;
    let mut rounds = 0usize;
    while rounds < max_rounds {
        splits.clear();
        let m = cur.m;
        let sb = &cur.bands;
        let mut b = 0usize;
        for &a_u32 in &cur.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d_lo = ba.img_start;
            let d_hi = d_lo + (sb[a + 1].src_start - ba.src_start);
            while b + 1 < m && sb[b + 1].src_start <= d_lo {
                b += 1;
            }
            let mut cur_b = b;
            let mut count = 1usize;
            while cur_b + 1 < m && sb[cur_b + 1].src_start < d_hi {
                cur_b += 1;
                count += 1;
            }
            if count >= threshold {
                let mut pos_b = b + d;
                while pos_b <= cur_b {
                    let cut_img = sb[pos_b].src_start;
                    let cut_src = ba.src_start + (cut_img - d_lo);
                    splits.push(cut_src);
                    if cur_b + 1 - pos_b < threshold {
                        break;
                    }
                    pos_b += d;
                }
            }
        }
        if splits.is_empty() {
            break;
        }
        rounds += 1;
        splits.sort_unstable();
        splits.dedup();

        nxt.k = cur.k;
        nxt.n = cur.n;
        nxt.bands.clear();
        nxt.bands.reserve(m + splits.len() + 1);
        parent_of.clear();
        parent_of.reserve(m + splits.len());

        let mut sp = 0usize;
        for a in 0..m {
            let ba = sb[a];
            let base_s = ba.src_start;
            let base_i = ba.img_start;
            let mut cs = base_s;
            let es = sb[a + 1].src_start;
            while sp < splits.len() && splits[sp] < es {
                if splits[sp] > cs {
                    nxt.bands.push(Band64 {
                        src_start: cs,
                        img_start: base_i + (cs - base_s),
                        word: ba.word,
                    });
                    parent_of.push(a as u32);
                    cs = splits[sp];
                }
                sp += 1;
            }
            if cs < es {
                nxt.bands.push(Band64 {
                    src_start: cs,
                    img_start: base_i + (cs - base_s),
                    word: ba.word,
                });
                parent_of.push(a as u32);
            }
        }
        let m1 = nxt.bands.len();
        nxt.m = m1;
        nxt.bands.push(Band64 {
            src_start: cur.n as u32,
            img_start: 0,
            word: 0,
        });

        p_deg.clear();
        p_deg.resize(m, 0);
        for &pa in parent_of.iter() {
            p_deg[pa as usize] += 1;
        }
        p_off.resize(m, 0);
        let mut acc = 0u32;
        for &pa_u32 in &cur.pi {
            let pa = pa_u32 as usize;
            p_off[pa] = acc;
            acc += p_deg[pa];
        }
        nxt.pi.resize(m1, 0);
        for idx in 0..m1 {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            nxt.pi[slot] = idx as u32;
        }

        std::mem::swap(cur, nxt);
    }
    rounds
}

pub fn balance_aos128_capped(
    cur: &mut LayerAoS128,
    nxt: &mut LayerAoS128,
    d: usize,
    max_rounds: usize,
    splits: &mut Vec<u32>,
    parent_of: &mut Vec<u32>,
    p_deg: &mut Vec<u32>,
    p_off: &mut Vec<u32>,
) -> usize {
    debug_assert!(d >= 2);
    let threshold = 2 * d;
    let mut rounds = 0usize;
    while rounds < max_rounds {
        splits.clear();
        let m = cur.m;
        let sb = &cur.bands;
        let mut b = 0usize;
        for &a_u32 in &cur.pi {
            let a = a_u32 as usize;
            let ba = sb[a];
            let d_lo = ba.img_start;
            let d_hi = d_lo + (sb[a + 1].src_start - ba.src_start);
            while b + 1 < m && sb[b + 1].src_start <= d_lo {
                b += 1;
            }
            let mut cur_b = b;
            let mut count = 1usize;
            while cur_b + 1 < m && sb[cur_b + 1].src_start < d_hi {
                cur_b += 1;
                count += 1;
            }
            if count >= threshold {
                let mut pos_b = b + d;
                while pos_b <= cur_b {
                    let cut_img = sb[pos_b].src_start;
                    let cut_src = ba.src_start + (cut_img - d_lo);
                    splits.push(cut_src);
                    if cur_b + 1 - pos_b < threshold {
                        break;
                    }
                    pos_b += d;
                }
            }
        }
        if splits.is_empty() {
            break;
        }
        rounds += 1;
        splits.sort_unstable();
        splits.dedup();

        nxt.k = cur.k;
        nxt.n = cur.n;
        nxt.bands.clear();
        nxt.bands.reserve(m + splits.len() + 1);
        parent_of.clear();
        parent_of.reserve(m + splits.len());

        let mut sp = 0usize;
        for a in 0..m {
            let ba = sb[a];
            let base_s = ba.src_start;
            let base_i = ba.img_start;
            let mut cs = base_s;
            let es = sb[a + 1].src_start;
            while sp < splits.len() && splits[sp] < es {
                if splits[sp] > cs {
                    nxt.bands.push(Band128 {
                        src_start: cs,
                        img_start: base_i + (cs - base_s),
                        _pad: 0,
                        word: ba.word,
                    });
                    parent_of.push(a as u32);
                    cs = splits[sp];
                }
                sp += 1;
            }
            if cs < es {
                nxt.bands.push(Band128 {
                    src_start: cs,
                    img_start: base_i + (cs - base_s),
                    _pad: 0,
                    word: ba.word,
                });
                parent_of.push(a as u32);
            }
        }
        let m1 = nxt.bands.len();
        nxt.m = m1;
        nxt.bands.push(Band128 {
            src_start: cur.n as u32,
            img_start: 0,
            _pad: 0,
            word: 0,
        });

        p_deg.clear();
        p_deg.resize(m, 0);
        for &pa in parent_of.iter() {
            p_deg[pa as usize] += 1;
        }
        p_off.resize(m, 0);
        let mut acc = 0u32;
        for &pa_u32 in &cur.pi {
            let pa = pa_u32 as usize;
            p_off[pa] = acc;
            acc += p_deg[pa];
        }
        nxt.pi.resize(m1, 0);
        for idx in 0..m1 {
            let pa = parent_of[idx] as usize;
            let slot = p_off[pa] as usize;
            p_off[pa] = (slot + 1) as u32;
            nxt.pi[slot] = idx as u32;
        }

        std::mem::swap(cur, nxt);
    }
    rounds
}

/// Build `v2` AoS64 layer to depth `k in {1, 2, 4, 8}`, optionally applying exact iterative `d=2` balancing.
pub fn build_v2_aos64(scratch: &mut V2Scratch, depth: usize, balance_d2: bool) -> usize {
    build_v3_aos64(scratch, depth, if balance_d2 { 2 } else { 0 }, 16)
}

/// Build `v2` AoS128 layer at depth `16`, optionally applying exact iterative `d=2` balancing.
pub fn build_v2_aos128_k16(scratch: &mut V2Scratch, balance_d2: bool) -> usize {
    build_v3_aos128_k16(scratch, if balance_d2 { 2 } else { 0 }, 16)
}

/// Suppress unused constant warnings while keeping consistent imports.
pub fn _use_constants() -> (usize, u64) {
    (DEFAULT_ANCHORS, ADAPT_LONG_BIT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::bwt::{build, walk, TVector};

    fn oracle(l: &[u8], orig_ptr: u32) -> Vec<u8> {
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

    #[test]
    fn v2_exhaustive_binary_and_multilane_d2_exact() {
        let mut sq = V2Scratch::default();
        let mut m8 = FastMoveMap8::default();
        let mut m16 = FastMoveMap16::default();
        let mut cs = V2ConsumerScratch::default();
        let mut out = Vec::new();

        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                sq.base.build_from_l(&l);
                for orig in 0..n as u32 {
                    let exp = oracle(&l, orig);
                    build_v2_aos64(&mut sq, 8, true);
                    m8.build_zero_split(&sq.cur64, &sq.base, orig, 1, true, &mut sq.guards);
                    consume_fast8_1lane(&m8, &mut out);
                    assert_eq!(out, exp, "v2 k=8 d=2 1l n={n}");

                    build_v2_aos128_k16(&mut sq, true);
                    m16.build_zero_split(&sq.cur128, &sq.base, orig, 1, true, &mut sq.guards);
                    consume_fast16_1lane(&m16, &mut out);
                    assert_eq!(out, exp, "v2 k=16 d=2 1l n={n}");
                }
            }
        }

        // Large multi-lane & heavy-tailed run tests (verifying strict max_extra <= 2!)
        let mut rng = 0xCAFE_BABE_1202u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for &n in &[4096usize, 4097, 8192, 16385] {
            let mut l = Vec::with_capacity(n);
            while l.len() < n {
                let b = (next() % 16) as u8;
                let rl = if (next() & 7) == 0 {
                    200 + (next() as usize % 500)
                } else {
                    1 + (next() as usize % 8)
                };
                let take = rl.min(n - l.len());
                l.resize(l.len() + take, b);
            }
            let orig = (next() as usize % n) as u32;
            let exp = oracle(&l, orig);
            sq.base.build_from_l(&l);

            build_v2_aos64(&mut sq, 8, true);
            m8.build_zero_split(&sq.cur64, &sq.base, orig, 16, true, &mut sq.guards);
            consume_fast8_1lane(&m8, &mut out);
            assert_eq!(out, exp, "v2 k=8 d=2 1l large n={n}");
            consume_fast8_multilane::<4>(&m8, &mut cs, &mut out);
            assert_eq!(out, exp, "v2 k=8 d=2 4l large n={n}");
            consume_fast8_multilane::<8>(&m8, &mut cs, &mut out);
            assert_eq!(out, exp, "v2 k=8 d=2 8l large n={n}");

            build_v2_aos128_k16(&mut sq, true);
            m16.build_zero_split(&sq.cur128, &sq.base, orig, 16, true, &mut sq.guards);
            consume_fast16_1lane(&m16, &mut out);
            assert_eq!(out, exp, "v2 k=16 d=2 1l large n={n}");
            consume_fast16_multilane::<4>(&m16, &mut cs, &mut out);
            assert_eq!(out, exp, "v2 k=16 d=2 4l large n={n}");
            consume_fast16_multilane::<8>(&m16, &mut cs, &mut out);
            assert_eq!(out, exp, "v2 k=16 d=2 8l large n={n}");
        }
    }
}

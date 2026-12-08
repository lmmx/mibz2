//! `v5g_opt_soa`: Zero-bounds-check fixed `[T; 65536]` L2-resident SoA topology +
//! single-pass zero-memset `tbl` (Theorem 3 `anchor_bkt`) + register-carried `K=1`
//! elimination + in-place `links1->bottom` + `extend_from_within` direct-to-spelling
//! `mat` with 8192-slot `u64` inline cache & 4096-slot `[u64; 2]` short cache.
//!
//! Standalone `#![forbid(unsafe_code)]` module.

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructStats, FlatSpanMap, PhaseTimings, INLINE32,
};
use crate::v5_multisentinel::{discover_top_3gram_v5, V5Detail, V5Scratch};
use std::time::Instant;

const NARROW_LIMIT: usize = 1 << 16;
const WIDE_LIMIT: usize = 1 << 18;
const WIDE_MASK: usize = WIDE_LIMIT - 1;
const CERTIFIED_WIDTH: u32 = 32_768;

const TAG_RULE64: u64 = 1u64 << 63;
const ID_MASK64: u64 = (1u64 << 28) - 1;
const LEN_SHIFT64: u32 = 28;
const LEN_MASK64: u64 = (1u64 << 35) - 1;
const INLINE_MASK64: u64 = (1u64 << 56) - 1;

const INLINE_SLOTS: usize = 8192;
const SHORT_SLOTS: usize = 4096;
const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn lit64(c: u8) -> u64 {
    (1u64 << 56) | u64::from(c)
}

#[inline(always)]
fn hlen64(h: u64) -> u32 {
    if (h & TAG_RULE64) == 0 {
        (h >> 56) as u32
    } else {
        ((h >> LEN_SHIFT64) & LEN_MASK64) as u32
    }
}

#[inline(always)]
fn u128_of_64(short_rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG_RULE64) == 0 {
        u128::from(h & INLINE_MASK64)
    } else {
        let r = short_rules[(h & ID_MASK64) as usize];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

#[inline(always)]
fn join64_fast(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if ((left | right) & TAG_RULE64) == 0 {
        let ll = (left >> 56) as u32;
        let rl = (right >> 56) as u32;
        let len = ll + rl;
        if len <= 7 {
            let lp = left & INLINE_MASK64;
            let rp = right & INLINE_MASK64;
            return (u64::from(len) << 56) | lp | (rp << (8 * ll));
        }
        let lp = u128::from(left & INLINE_MASK64);
        let rp = u128::from(right & INLINE_MASK64);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id;
    }
    let ll = hlen64(left);
    let rl = hlen64(right);
    let len = ll + rl;
    if len <= 15 {
        let lp = u128_of_64(short_rules, left);
        let rp = u128_of_64(short_rules, right);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id
    }
}

fn power64_fast(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    word: u64,
    q: u32,
) -> u64 {
    let (mut acc, mut base, mut e) = (0u64, word, q);
    loop {
        if (e & 1) == 1 {
            acc = if acc == 0 {
                base
            } else {
                join64_fast(short_rules, long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join64_fast(short_rules, long_rules, base, base);
    }
}

/// Lazily allocated wide (`u32` links) SoA link arrays for Open blocks with
/// `65_516 <= r < 262_120`. Indexed with `& WIDE_MASK` so LLVM elides bounds checks safely.
pub struct WideLinks {
    pub links0: Box<[[u32; 2]; WIDE_LIMIT]>,
    pub links1: Box<[[u32; 2]; WIDE_LIMIT]>,
}

impl WideLinks {
    fn new_boxed() -> Box<Self> {
        Box::new(Self {
            links0: vec![[0u32; 2]; WIDE_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            links1: vec![[0u32; 2]; WIDE_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
        })
    }
}

/// Heap-allocated fixed SoA arrays: LLVM proves `usize::from(u16) < WIDE_LIMIT` and
/// `(id as usize) & WIDE_MASK < WIDE_LIMIT` statically, eliminating 100% of bounds checks
/// across `tbl`, `elim`, and `mat` with `#![forbid(unsafe_code)]`!
/// Dictionary materialization ordering for `v5h_fused_surgical`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum V5MatOrder {
    /// Verbatim `v5h_fused_surgical` anchor-band order (`S0`).
    BandOrder,
    /// `S5a`: descending expanded length order (`long_rules` memo reuse).
    TopDown,
    /// `S5b`: descending expanded length order + `short_rules` (`8..15 B`) memo reuse.
    TopDownShortMemo,
    /// `S5c`: hot bands (`w >= 2`) first in descending length order, then cold (`w == 1`),
    /// with both `long_rules` and `short_rules` memo reuse.
    TopDownHot,
}

pub struct V5OptScratch {
    pub base: V5Scratch,
    pub links0: Box<[[u16; 2]; NARROW_LIMIT]>,
    pub links1: Box<[[u16; 2]; NARROW_LIMIT]>,
    pub widths: Box<[u16; WIDE_LIMIT]>,
    pub words: Box<[u64; WIDE_LIMIT]>,
    pub wide: Option<Box<WideLinks>>,
    pub inline_keys: Box<[u64; INLINE_SLOTS]>,
    pub inline_codes: Box<[u32; INLINE_SLOTS]>,
    pub short_keys: Box<[[u64; 2]; SHORT_SLOTS]>,
    pub short_lens: Box<[u8; SHORT_SLOTS]>,
    pub short_codes: Box<[u32; SHORT_SLOTS]>,
    pub pairs: Box<[u32; 2 * PAIR_SLOTS]>,
    pub contents: Box<[u32; CONTENT_SLOTS]>,
    pub band_buf: Vec<(u32, u32, u32, u64)>,
    pub band_order: Vec<u32>,
    pub band_codes: Vec<u32>,
    pub short_memo: Vec<u32>,
    pub dag_inherit_hits: usize,
    pub dag_inherit_bytes: usize,
    pub last_detail: V5Detail,
}

impl Default for V5OptScratch {
    fn default() -> Self {
        Self {
            base: V5Scratch::default(),
            links0: vec![[0u16; 2]; NARROW_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            links1: vec![[0u16; 2]; NARROW_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            widths: vec![0u16; WIDE_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            words: vec![0u64; WIDE_LIMIT]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            wide: None,
            inline_keys: vec![0u64; INLINE_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            inline_codes: vec![0u32; INLINE_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            short_keys: vec![[0u64; 2]; SHORT_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            short_lens: vec![0u8; SHORT_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            short_codes: vec![0u32; SHORT_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            pairs: vec![0u32; 2 * PAIR_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            contents: vec![0u32; CONTENT_SLOTS]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            band_buf: Vec::new(),
            band_order: Vec::new(),
            band_codes: Vec::new(),
            short_memo: Vec::new(),
            dag_inherit_hits: 0,
            dag_inherit_bytes: 0,
            last_detail: V5Detail::default(),
        }
    }
}

/// Single-pass zero-`push`, zero-`memset`, zero-bounds-check `tbl` on fixed SoA!
#[allow(clippy::too_many_arguments)]
fn build_singlepass_fixed_u16(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    links0: &mut [[u16; 2]; NARROW_LIMIT],
    links1: &mut [[u16; 2]; NARROW_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
) -> usize {
    let r = run_byte.len();

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(geom.l3);
    push_cut(geom.r3);
    if geom.orig_outside {
        push_cut(geom.orig_ptr);
        push_cut(geom.orig_ptr + 1);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    let mut anchor_bkt = [0u8; 256];
    {
        let c_l3 = starts.partition_point(|&s| s <= geom.l3).saturating_sub(1);
        anchor_bkt[c_l3] = 1;
        if geom.orig_outside {
            let c_p = starts
                .partition_point(|&s| s <= geom.orig_ptr)
                .saturating_sub(1);
            anchor_bkt[c_p] = 1;
        }
    }
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    let mut f_a = [(0u16, 0u16); 256];
    let mut f_b = [(0u16, 0u16); 256];
    let mut a_ranges = [(0u16, 0u16); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u16, 0u16); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut cur_in_a_l = geom.is_anchor(0);
    let mut next_id: u16 = 1;

    let mut emit_node = |links0: &mut [[u16; 2]; NARROW_LIMIT],
                         links1: &mut [[u16; 2]; NARROW_LIMIT],
                         widths: &mut [u16; WIDE_LIMIT],
                         words: &mut [u64; WIDE_LIMIT],
                         w: u32,
                         lit: u64,
                         ci: usize,
                         in_a_f: bool,
                         in_a_l: bool| {
        let id = next_id;
        next_id += 1;
        let idu = usize::from(id);

        let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
        let prev0 = list0.1;
        links0[idu] = [prev0, 0];
        links1[idu] = [id - 1, id + 1];
        widths[idu] = w as u16;
        words[idu] = lit;
        if prev0 == 0 {
            list0.0 = id;
        } else {
            links0[usize::from(prev0)][1] = id;
        }
        list0.1 = id;

        if in_a_l {
            if na_ranges > 0 && a_ranges[na_ranges - 1].1 + 1 == id {
                a_ranges[na_ranges - 1].1 = id;
            } else {
                a_ranges[na_ranges] = (id, id);
                na_ranges += 1;
            }
        } else if nb_ranges > 0 && b_ranges[nb_ranges - 1].1 + 1 == id {
            b_ranges[nb_ranges - 1].1 = id;
        } else {
            b_ranges[nb_ranges] = (id, id);
            nb_ranges += 1;
        }
    };

    for j in 0..r {
        let u = run_pos[j];
        let u_end = run_pos[j + 1];
        let w = u_end - u;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t = cur_f[ci];
        let t_end = t + w;
        cur_f[ci] = t_end;
        let lit = lit64(c);

        if next_u_cut <= u {
            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }
            cur_in_a_l = geom.is_anchor(u);
        }

        if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
            let in_a_f = anchor_bkt[ci] != 0 && geom.is_anchor(t);
            emit_node(
                links0, links1, widths, words, w, lit, ci, in_a_f, cur_in_a_l,
            );
            if t_end == next_t_cut[ci] {
                let mut nxt = u32::MAX;
                let be = bkt_end[ci];
                for &p in &cuts[..ncuts] {
                    if p > t_end && p < be {
                        nxt = p;
                        break;
                    }
                }
                next_t_cut[ci] = nxt;
            }
        } else {
            let mut offs = [0u32; 10];
            let mut noffs = 2usize;
            offs[0] = 0;
            offs[1] = w;
            for &p in &cuts[..ncuts] {
                if p > t && p < t_end {
                    offs[noffs] = p - t;
                    noffs += 1;
                }
                if p > u && p < u_end {
                    offs[noffs] = p - u;
                    noffs += 1;
                }
            }
            if noffs == 2 {
                emit_node(
                    links0,
                    links1,
                    widths,
                    words,
                    w,
                    lit,
                    ci,
                    geom.is_anchor(t),
                    geom.is_anchor(u),
                );
            } else {
                offs[..noffs].sort_unstable();
                let mut prev_o = 0u32;
                for &o in &offs[1..noffs] {
                    if o == prev_o {
                        continue;
                    }
                    let sw = o - prev_o;
                    let st = t + prev_o;
                    let su = u + prev_o;
                    emit_node(
                        links0,
                        links1,
                        widths,
                        words,
                        sw,
                        lit,
                        ci,
                        geom.is_anchor(st),
                        geom.is_anchor(su),
                    );
                    prev_o = o;
                }
            }
            if t_end >= next_t_cut[ci] {
                let mut nxt = u32::MAX;
                let be = bkt_end[ci];
                for &p in &cuts[..ncuts] {
                    if p > t_end && p < be {
                        nxt = p;
                        break;
                    }
                }
                next_t_cut[ci] = nxt;
            }
        }
    }

    let mut prev0: u16 = 0;
    for &(head, tail) in f_a.iter().chain(f_b.iter()) {
        if tail == 0 {
            continue;
        }
        links0[usize::from(prev0)][1] = head;
        links0[usize::from(head)][0] = prev0;
        prev0 = tail;
    }
    links0[usize::from(prev0)][1] = 0;
    links0[0][0] = prev0;

    let mut prev1: u16 = 0;
    for &(lo, hi) in a_ranges[..na_ranges]
        .iter()
        .chain(b_ranges[..nb_ranges].iter())
    {
        links1[usize::from(prev1)][1] = lo;
        links1[usize::from(lo)][0] = prev1;
        prev1 = hi;
    }
    links1[usize::from(prev1)][1] = 0;
    links1[0][0] = prev1;

    usize::from(next_id - 1)
}

/// Zero-bounds-check register-carried `K=1` elimination on fixed `[T; 65536]` SoA!
fn eliminate_fixed_u16_64<const SPIRALS: bool>(
    links0: &mut [[u16; 2]; NARROW_LIMIT],
    links1: &mut [[u16; 2]; NARROW_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    if left == 0 {
        return (0, 0);
    }
    let mut steps = 0u64;
    let mut spirals = 0u64;

    let mut x = links0[0][0];
    let mut y = links1[0][0];
    let mut aw = u32::from(widths[usize::from(x)]);
    let mut bw = u32::from(widths[usize::from(y)]);
    let mut wx = words[usize::from(x)];
    let mut wy = words[usize::from(y)];

    while left > 0 {
        if SPIRALS && x != y {
            if aw > bw && links1[usize::from(y)][0] == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power64_fast(short_rules, long_rules, wx, q);
                wy = join64_fast(short_rules, long_rules, wy, tail);
                words[usize::from(y)] = wy;
                aw -= q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && links0[usize::from(x)][0] == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power64_fast(short_rules, long_rules, wy, q);
                wx = join64_fast(short_rules, long_rules, head, wx);
                words[usize::from(x)] = wx;
                bw -= q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        steps += 1;
        if x == y {
            left -= aw;
            let nx = links0[usize::from(x)][0];
            let ny = links1[usize::from(x)][0];
            x = nx;
            y = ny;
            if left > 0 {
                aw = u32::from(widths[usize::from(x)]);
                bw = u32::from(widths[usize::from(y)]);
                wx = words[usize::from(x)];
                wy = words[usize::from(y)];
            }
            continue;
        }

        let joined = join64_fast(short_rules, long_rules, wy, wx);
        if aw < bw {
            left -= aw;
            bw -= aw;
            let px0 = links0[usize::from(x)][0];
            if px0 == y {
                wx = joined;
                continue;
            }
            let ny0 = links0[usize::from(y)][1];
            links0[usize::from(x)] = [y, ny0];
            links0[usize::from(y)][1] = x;
            links0[usize::from(ny0)][0] = x;
            words[usize::from(x)] = joined;
            widths[usize::from(x)] = aw as u16;
            x = px0;
            aw = u32::from(widths[usize::from(x)]);
            wx = words[usize::from(x)];
        } else if aw > bw {
            left -= bw;
            aw -= bw;
            let py1 = links1[usize::from(y)][0];
            if py1 == x {
                wy = joined;
                continue;
            }
            let nx1 = links1[usize::from(x)][1];
            links1[usize::from(y)] = [x, nx1];
            links1[usize::from(x)][1] = y;
            links1[usize::from(nx1)][0] = y;
            words[usize::from(y)] = joined;
            widths[usize::from(y)] = bw as u16;
            y = py1;
            bw = u32::from(widths[usize::from(y)]);
            wy = words[usize::from(y)];
        } else {
            left -= aw;
            let px0 = links0[usize::from(x)][0];
            let py1 = links1[usize::from(y)][0];
            words[usize::from(x)] = joined;
            widths[usize::from(x)] = aw as u16;
            if px0 == y {
                let py0 = links0[usize::from(y)][0];
                links0[usize::from(py0)][1] = x;
                links0[usize::from(x)][0] = py0;
                wx = joined;
                y = py1;
                if left > 0 {
                    bw = u32::from(widths[usize::from(y)]);
                    wy = words[usize::from(y)];
                }
            } else {
                let [py0, ny0] = links0[usize::from(y)];
                links0[usize::from(x)] = [py0, ny0];
                links0[usize::from(py0)][1] = x;
                links0[usize::from(ny0)][0] = x;
                x = px0;
                y = py1;
                if left > 0 {
                    aw = u32::from(widths[usize::from(x)]);
                    bw = u32::from(widths[usize::from(y)]);
                    wx = words[usize::from(x)];
                    wy = words[usize::from(y)];
                }
            }
        }
    }

    links0[0][0] = x;
    links0[usize::from(x)][1] = 0;
    links1[0][0] = y;
    links1[usize::from(y)][1] = 0;

    (steps, spirals)
}

#[inline]
fn assign_bottom_fixed(
    links1: &mut [[u16; 2]; NARROW_LIMIT],
    widths: &[u16; WIDE_LIMIT],
    rows: u32,
) {
    let mut first = links1[0][1];
    let mut last = links1[0][0];
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = links1[usize::from(first)][1];
        let prev = links1[usize::from(last)][0];
        let wf = u32::from(widths[usize::from(first)]);
        hi -= u32::from(widths[usize::from(last)]);
        links1[usize::from(first)] = [lo as u16, (lo >> 16) as u16];
        links1[usize::from(last)] = [hi as u16, (hi >> 16) as u16];
        lo += wf;
        if next == last {
            debug_assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        links1[usize::from(first)] = [lo as u16, (lo >> 16) as u16];
        lo += u32::from(widths[usize::from(first)]);
    }
    debug_assert_eq!(lo, hi);
}

#[inline(always)]
fn hash_bytes_long(bytes: &[u8]) -> usize {
    let len = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(len - 8);
    let mid = part(len / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 30)) as usize
}

/// Direct-to-spelling expansion using `Vec::extend_from_within` (zero `memset(0)` + zero `tmp_word` copy!).
fn expand64_direct_within(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    spelling: &mut Vec<u8>,
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    let base_start = spelling.len();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE64) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            spelling.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK64) as usize;
            let len = ((h >> LEN_SHIFT64) & LEN_MASK64) as usize;
            if len <= 15 {
                let r = short_rules[id];
                let b0 = r[0].to_le_bytes();
                let b1 = r[1].to_le_bytes();
                spelling.extend_from_slice(&b0);
                spelling.extend_from_slice(&b1[..len - 8]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    spelling.extend_from_within(s..s + len);
                } else {
                    rel_memos.push((id as u32, (spelling.len() - base_start) as u32));
                    let r = long_rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5g(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    inline_keys: &mut [u64; INLINE_SLOTS],
    inline_codes: &mut [u32; INLINE_SLOTS],
    short_keys: &mut [[u64; 2]; SHORT_SLOTS],
    short_lens: &mut [u8; SHORT_SLOTS],
    short_codes: &mut [u32; SHORT_SLOTS],
    memo: &mut [u32],
    pairs: &mut [u32; 2 * PAIR_SLOTS],
    contents: &mut [u32; CONTENT_SLOTS],
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    if (handle & TAG_RULE64) == 0 {
        let slot =
            ((handle.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 51) as usize & (INLINE_SLOTS - 1);
        if inline_keys[slot] == handle {
            return inline_codes[slot];
        }
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(&buf[..len]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        inline_keys[slot] = handle;
        inline_codes[slot] = c;
        return c;
    }

    let id = (handle & ID_MASK64) as u32;
    let len = ((handle >> LEN_SHIFT64) & LEN_MASK64) as usize;

    if len <= 15 {
        let r = short_rules[id as usize];
        let h = r[0].wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ r[1].rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let slot = ((h ^ (h >> 30)) as usize) & (SHORT_SLOTS - 1);
        if short_lens[slot] == len as u8 && short_keys[slot] == r {
            return short_codes[slot];
        }
        let start = rep.spelling.len() as u32;
        let b0 = r[0].to_le_bytes();
        let b1 = r[1].to_le_bytes();
        rep.spelling.extend_from_slice(&b0);
        rep.spelling.extend_from_slice(&b1[..len - 8]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        short_keys[slot] = r;
        short_lens[slot] = len as u8;
        short_codes[slot] = c;
        return c;
    }

    let pkey = id + 1;
    let pslot = 2 * ((pkey.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == pkey {
        return pairs[pslot + 1];
    }

    let m = memo[id as usize];
    let code = if m != u32::MAX {
        let start = m as usize;
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let found = if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == len && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            prev - 1
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(m));
            contents[cslot] = c + 1;
            c
        }
    } else {
        let start = rep.spelling.len();
        expand64_direct_within(
            handle,
            short_rules,
            long_rules,
            memo,
            &mut rep.spelling,
            stack,
            rel_memos,
        );
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let mut hit: Option<(u32, u32)> = None;
        if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32;
            if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                hit = Some((prev - 1, os));
            }
        }
        let (c, base_start) = if let Some((old_code, old_start)) = hit {
            rep.spelling.truncate(start);
            (old_code, old_start)
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | (start as u64));
            contents[cslot] = c + 1;
            (c, start as u32)
        };
        for &(sub_id, rel_off) in rel_memos.iter() {
            memo[sub_id as usize] = base_start + rel_off;
        }
        c
    };

    pairs[pslot] = pkey;
    pairs[pslot + 1] = code;
    code
}

pub fn construct_v5g_opt_soa(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5OptScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_v5(records, n, orig_ptr, enforce_guard, &mut scratch.base)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 16;
    if max_nodes >= NARROW_LIMIT - 1 || widest > u16::MAX as u32 {
        return crate::v5_multisentinel::construct_v5a_soa_k1(
            records,
            n,
            orig_ptr,
            enforce_guard,
            &mut scratch.base,
            rep,
        );
    }

    let t_tbl0 = Instant::now();
    let initial_nodes = build_singlepass_fixed_u16(
        &scratch.base.run_pos,
        &scratch.base.run_byte,
        &disc.starts,
        n as u32,
        geom,
        &mut scratch.links0,
        &mut scratch.links1,
        &mut scratch.widths,
        &mut scratch.words,
    );
    scratch.base.short_rules.clear();
    scratch.base.long_rules.clear();
    let t_tbl1 = Instant::now();
    timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    let t_prop0 = Instant::now();
    let b_len = n as u32 - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_fixed_u16_64::<true>(
            &mut scratch.links0,
            &mut scratch.links1,
            &mut scratch.widths,
            &mut scratch.words,
            &mut scratch.base.short_rules,
            &mut scratch.base.long_rules,
            b_len,
        )
    } else {
        eliminate_fixed_u16_64::<false>(
            &mut scratch.links0,
            &mut scratch.links1,
            &mut scratch.widths,
            &mut scratch.words,
            &mut scratch.base.short_rules,
            &mut scratch.base.long_rules,
            b_len,
        )
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
    assign_bottom_fixed(&mut scratch.links1, &scratch.widths, geom.m as u32);

    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    scratch.base.memo.clear();
    scratch
        .base
        .memo
        .resize(scratch.base.long_rules.len(), u32::MAX);
    scratch.inline_keys.fill(0);
    scratch.short_lens.fill(0);
    scratch.pairs.fill(0);
    scratch.contents.fill(0);

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = scratch.links0[0][1];
    while id != 0 {
        surviving_nodes += 1;
        let idu = usize::from(id);
        let w = usize::from(scratch.widths[idu]);
        let [blo, bhi] = scratch.links1[idu];
        let dst = u32::from(blo) | (u32::from(bhi) << 16);
        let handle = scratch.words[idu];
        let code = intern_v5g(
            handle,
            &scratch.base.short_rules,
            &scratch.base.long_rules,
            &mut scratch.inline_keys,
            &mut scratch.inline_codes,
            &mut scratch.short_keys,
            &mut scratch.short_lens,
            &mut scratch.short_codes,
            &mut scratch.base.memo,
            &mut scratch.pairs,
            &mut scratch.contents,
            &mut scratch.base.stack,
            &mut scratch.base.rel_memos,
            rep,
        );
        if !wide && code >= code_cap {
            wide = true;
            rep.extra.resize(geom.m, 0);
            let mask = (1u32 << bits) - 1;
            for i in 0..k {
                let edge = rep.edges[i];
                rep.extra[i] = edge >> bits;
                rep.edges[i] = edge & mask;
            }
        }
        if !wide {
            let shifted = code << bits;
            for (slot, dst_i) in rep.edges[k..k + w].iter_mut().zip(dst..) {
                *slot = shifted | dst_i;
            }
        } else {
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
        k += w;
        id = scratch.links0[idu][1];
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

    let active_nodes = initial_nodes + 1;
    let topo_len_bytes = active_nodes * 18;
    let cache_bytes = INLINE_SLOTS * 12 + SHORT_SLOTS * 21 + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = topo_len_bytes
        + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
        + scratch.base.memo.len() * 4
        + cache_bytes;
    let peak_cap_bytes = NARROW_LIMIT * 8
        + WIDE_LIMIT * 10
        + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
        + scratch.base.memo.capacity() * 4
        + cache_bytes;

    scratch.last_detail = V5Detail {
        initial_nodes: initial_nodes as u64,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes: peak_cap_bytes,
    };

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: rules_count,
        pieces: surviving_nodes,
        levels: spirals,
    })
}

// ---------------------------------------------------------------------------
// `v5h_fused_surgical`: Fused Pass-1a `maximal` -> fixed SoA linking (narrow
// `u16` for `r < 65_516`, wide `u32` for `65_516 <= r < 262_120`, both with
// zero bounds checks!) + O(2-bucket) surgical cut-splitting & conjugation
// (Theorem 3), eliminating the entire Phase-2 `tbl` pass on 100% of Open blocks!
// ---------------------------------------------------------------------------

#[allow(clippy::large_enum_variant)]
enum FusedLink {
    Narrow([(u16, u16); 256]),
    Wide([(u32, u32); 256]),
    None,
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn split_node_at_u16(
    id: u16,
    off: u32,
    next_id: &mut u16,
    links0: &mut [[u16; 2]; NARROW_LIMIT],
    links1: &mut [[u16; 2]; NARROW_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
) -> u16 {
    let nid = *next_id;
    *next_id += 1;
    let idu = usize::from(id);
    let nidu = usize::from(nid);
    let w = u32::from(widths[idu]);
    widths[idu] = off as u16;
    widths[nidu] = (w - off) as u16;
    words[nidu] = words[idu];
    let n0 = links0[idu][1];
    links0[nidu] = [id, n0];
    links0[idu][1] = nid;
    links0[usize::from(n0)][0] = nid;
    let n1 = links1[idu][1];
    links1[nidu] = [id, n1];
    links1[idu][1] = nid;
    links1[usize::from(n1)][0] = nid;
    nid
}

#[inline(always)]
fn splice_range_to_front_u16(
    links: &mut [[u16; 2]; NARROW_LIMIT],
    head: u16,
    tail: u16,
    after: u16,
) {
    if links[usize::from(after)][1] == head {
        return;
    }
    let p = links[usize::from(head)][0];
    let n = links[usize::from(tail)][1];
    links[usize::from(p)][1] = n;
    links[usize::from(n)][0] = p;
    let an = links[usize::from(after)][1];
    links[usize::from(head)][0] = after;
    links[usize::from(tail)][1] = an;
    links[usize::from(after)][1] = head;
    links[usize::from(an)][0] = tail;
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn split_node_at_u32(
    id: u32,
    off: u32,
    next_id: &mut u32,
    links0: &mut [[u32; 2]; WIDE_LIMIT],
    links1: &mut [[u32; 2]; WIDE_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
) -> u32 {
    let nid = *next_id;
    *next_id += 1;
    let idu = (id as usize) & WIDE_MASK;
    let nidu = (nid as usize) & WIDE_MASK;
    let w = u32::from(widths[idu]);
    widths[idu] = off as u16;
    widths[nidu] = (w - off) as u16;
    words[nidu] = words[idu];
    let n0 = links0[idu][1];
    links0[nidu] = [id, n0];
    links0[idu][1] = nid;
    links0[(n0 as usize) & WIDE_MASK][0] = nid;
    let n1 = links1[idu][1];
    links1[nidu] = [id, n1];
    links1[idu][1] = nid;
    links1[(n1 as usize) & WIDE_MASK][0] = nid;
    nid
}

#[inline(always)]
fn splice_range_to_front_u32(links: &mut [[u32; 2]; WIDE_LIMIT], head: u32, tail: u32, after: u32) {
    let au = (after as usize) & WIDE_MASK;
    if links[au][1] == head {
        return;
    }
    let hu = (head as usize) & WIDE_MASK;
    let tu = (tail as usize) & WIDE_MASK;
    let p = links[hu][0];
    let n = links[tu][1];
    links[(p as usize) & WIDE_MASK][1] = n;
    links[(n as usize) & WIDE_MASK][0] = p;
    let an = links[au][1];
    links[hu][0] = after;
    links[tu][1] = an;
    links[au][1] = head;
    links[(an as usize) & WIDE_MASK][0] = tail;
}

/// Fused Pass 1a (`maximal`) + Pass 1b + Pass 1c (`discover_top_3gram`):
/// - On `enforce_guard && records.len() * 3 > n` (`guard_random`), runs a zero-allocation
///   `counts`-only check over `records` first so non-Open random blocks decline in ~0.2 ms.
/// - On `records.len() < NARROW_LIMIT - 20`, fuses directly into `u16` fixed-65536 SoA.
/// - On `NARROW_LIMIT - 20 <= records.len() < WIDE_LIMIT - 20`, lazily allocates `WideSoa`
///   and fuses directly into `u32` fixed-262144 SoA (covering 100% of Open Wikidata blocks!).
#[allow(clippy::too_many_arguments)]
fn discover_and_link_v5h(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5OptScratch,
) -> Result<Option<(crate::constructors::Discovery, u32, FusedLink)>, &'static str> {
    use crate::constructors::{Discovery, MAX_BLOCK_N};
    use crate::open_core::maximal;

    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    let min_req = if enforce_guard {
        (n as u32).div_ceil(200)
    } else {
        0
    };

    // Fast zero-allocation early decline on dense/random blocks (`records.len() * 3 > n`),
    // where `Open`-regime `r/n < 0.21` never applies.
    if enforce_guard && records.len() * 3 > n {
        let mut c0 = [0u32; 256];
        let mut tot = 0u32;
        for &rec in records {
            let w = u32::from(rec & 255);
            c0[usize::from(rec >> 8)] += w;
            tot += w;
        }
        if tot as usize != n {
            return Err("records total width != n");
        }
        let mut mc = 0u32;
        for &cnt in &c0 {
            if cnt > mc {
                mc = cnt;
            }
        }
        if mc < min_req {
            return Ok(None);
        }
    }

    scratch.base.ensure_init();
    scratch.base.run_pos.clear();
    scratch.base.run_byte.clear();
    let est_r = records.len().min(n);
    if scratch.base.run_pos.capacity() < est_r + 1 {
        let add = est_r + 1 - scratch.base.run_pos.len();
        scratch.base.run_pos.reserve(add);
    }
    if scratch.base.run_byte.capacity() < est_r {
        let add = est_r - scratch.base.run_byte.len();
        scratch.base.run_byte.reserve(add);
    }

    let mut counts = [0u32; 256];
    let mut total_pos = 0u32;
    let mut widest = 0u32;
    let allow_fuse = !enforce_guard || records.len() * 3 <= n;

    let fused_link = if allow_fuse && records.len() < NARROW_LIMIT - 20 {
        let links0 = &mut scratch.links0;
        let links1 = &mut scratch.links1;
        let widths = &mut scratch.widths;
        let words = &mut scratch.words;
        let run_pos = &mut scratch.base.run_pos;
        let run_byte = &mut scratch.base.run_byte;
        let mut f_all = [(0u16, 0u16); 256];
        let mut next_id = 1u32;
        let mut ok = true;

        maximal(records, |c, pos, width| {
            run_pos.push(pos);
            run_byte.push(c);
            let ci = usize::from(c);
            counts[ci] += width;
            if width > widest {
                widest = width;
            }
            total_pos = pos + width;
            if ok {
                if width <= u16::MAX as u32 {
                    let id = next_id as u16;
                    let idu = usize::from(id);
                    let list = &mut f_all[ci];
                    let prev0 = list.1;
                    links0[idu] = [prev0, 0];
                    links1[idu] = [id - 1, id + 1];
                    widths[idu] = width as u16;
                    words[idu] = lit64(c);
                    if prev0 == 0 {
                        list.0 = id;
                    } else {
                        links0[usize::from(prev0)][1] = id;
                    }
                    list.1 = id;
                    next_id += 1;
                } else {
                    ok = false;
                }
            }
        });
        if ok {
            FusedLink::Narrow(f_all)
        } else {
            FusedLink::None
        }
    } else if allow_fuse && records.len() < WIDE_LIMIT - 20 {
        let wide = scratch.wide.get_or_insert_with(WideLinks::new_boxed);
        let links0 = &mut wide.links0;
        let links1 = &mut wide.links1;
        let widths = &mut scratch.widths;
        let words = &mut scratch.words;
        let run_pos = &mut scratch.base.run_pos;
        let run_byte = &mut scratch.base.run_byte;
        let mut f_all = [(0u32, 0u32); 256];
        let mut next_id = 1u32;
        let mut ok = true;

        maximal(records, |c, pos, width| {
            run_pos.push(pos);
            run_byte.push(c);
            let ci = usize::from(c);
            counts[ci] += width;
            if width > widest {
                widest = width;
            }
            total_pos = pos + width;
            if ok {
                if width <= u16::MAX as u32 {
                    let id = next_id;
                    let idu = (id as usize) & WIDE_MASK;
                    let list = &mut f_all[ci];
                    let prev0 = list.1;
                    links0[idu] = [prev0, 0];
                    links1[idu] = [id - 1, id + 1];
                    widths[idu] = width as u16;
                    words[idu] = lit64(c);
                    if prev0 == 0 {
                        list.0 = id;
                    } else {
                        links0[(prev0 as usize) & WIDE_MASK][1] = id;
                    }
                    list.1 = id;
                    next_id += 1;
                } else {
                    ok = false;
                }
            }
        });
        if ok {
            FusedLink::Wide(f_all)
        } else {
            FusedLink::None
        }
    } else {
        maximal(records, |c, pos, width| {
            scratch.base.run_pos.push(pos);
            scratch.base.run_byte.push(c);
            counts[usize::from(c)] += width;
            if width > widest {
                widest = width;
            }
            total_pos = pos + width;
        });
        FusedLink::None
    };

    if total_pos as usize != n {
        return Err("records total width != n");
    }
    scratch.base.run_pos.push(total_pos);
    let r = scratch.base.run_byte.len();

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

    // Pass 1b: collect packed 2-gram entries + bkt_first_run[256]
    let tg = &mut scratch.base.two_grams_packed;
    for v in tg.iter_mut() {
        v.clear();
    }
    let touched = &mut scratch.base.bnb_touched;
    touched.clear();
    let mut in_bkt = [0u32; 256];
    let mut max_2gram = [0u32; 256];
    let mut bkt_first_run = [0u32; 256];
    let mut global_max_2gram = 0u32;
    let mut j = 0usize;
    let mut y = 0u32;
    let run_pos = &scratch.base.run_pos;
    let run_byte = &scratch.base.run_byte;

    for c2 in 0..256 {
        bkt_first_run[c2] = j as u32;
        let c2_end = starts[c2] + counts[c2];
        while y < c2_end {
            let r_end = run_pos[j + 1];
            let step_end = r_end.min(c2_end);
            let ov = step_end - y;
            let c1 = usize::from(run_byte[j]);
            if in_bkt[c1] == 0 {
                touched.push(c1 as u8);
            }
            in_bkt[c1] += ov;
            y = step_end;
            if y == r_end {
                j += 1;
            }
        }
        let c2_tag = (c2 as u32) << 20;
        for &c1b in touched.iter() {
            let c1 = usize::from(c1b);
            let len2 = in_bkt[c1];
            in_bkt[c1] = 0;
            tg[c1].push(c2_tag | len2);
            if len2 > max_2gram[c1] {
                max_2gram[c1] = len2;
                if len2 > global_max_2gram {
                    global_max_2gram = len2;
                }
            }
        }
        touched.clear();
    }

    if enforce_guard && global_max_2gram < min_req {
        return Ok(None);
    }

    // Pass 1c: Zero-binary-search BnB over c1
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
        let mut rj = bkt_first_run[c1] as usize;
        let tg_len = tg[c1].len();
        for ti in 0..tg_len {
            let len2 = tg[c1][ti] & 0xF_FFFF;
            let end2 = y_cur + len2;
            if len2 >= best_len {
                while rj + 1 < r && run_pos[rj + 1] <= y_cur {
                    rj += 1;
                }
                let mut yy = y_cur;
                while yy < end2 {
                    let r_end = run_pos[rj + 1];
                    let step_end = r_end.min(end2);
                    let ov = step_end - yy;
                    let c0 = usize::from(run_byte[rj]);
                    if in_bkt[c0] == 0 {
                        touched.push(c0 as u8);
                    }
                    in_bkt[c0] += ov;
                    yy = step_end;
                    if yy == r_end {
                        rj += 1;
                    }
                }
                for &c0b in touched.iter() {
                    let c0 = usize::from(c0b);
                    let len3 = in_bkt[c0];
                    in_bkt[c0] = 0;
                    if len3 >= best_len {
                        let mut lo3 = starts[c0];
                        for &e in &tg[c0] {
                            let ec = (e >> 20) as usize;
                            if ec >= c1 {
                                break;
                            }
                            lo3 += e & 0xF_FFFF;
                        }
                        if y_cur > c1_start {
                            let mut pj = bkt_first_run[c1] as usize;
                            let mut py = c1_start;
                            while py < y_cur {
                                let r_end = run_pos[pj + 1];
                                let step_end = r_end.min(y_cur);
                                if run_byte[pj] == c0b {
                                    lo3 += step_end - py;
                                }
                                py = step_end;
                                if py == r_end {
                                    pj += 1;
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
                touched.clear();
            }
            y_cur = end2;
        }
    }

    if !found_any {
        return Ok(None);
    }

    Ok(Some((
        Discovery {
            l3: best_lo,
            r3: best_lo + best_len,
            starts,
            r,
        },
        widest,
        fused_link,
    )))
}

#[inline(always)]
fn anchor_intervals(geom: AnchorGeom) -> ([(u32, u32); 2], usize) {
    let mut ivs = [(0u32, 0u32); 2];
    let nivs = if !geom.orig_outside {
        ivs[0] = (geom.l3, geom.r3);
        1
    } else if geom.orig_ptr + 1 == geom.l3 {
        ivs[0] = (geom.orig_ptr, geom.r3);
        1
    } else if geom.orig_ptr == geom.r3 {
        ivs[0] = (geom.l3, geom.orig_ptr + 1);
        1
    } else if geom.orig_ptr < geom.l3 {
        ivs[0] = (geom.orig_ptr, geom.orig_ptr + 1);
        ivs[1] = (geom.l3, geom.r3);
        2
    } else {
        ivs[0] = (geom.l3, geom.r3);
        ivs[1] = (geom.orig_ptr, geom.orig_ptr + 1);
        2
    };
    (ivs, nivs)
}

#[allow(clippy::too_many_arguments)]
fn surgical_conjugate_u16(
    r: usize,
    run_pos: &[u32],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    f_all: &[(u16, u16); 256],
    links0: &mut [[u16; 2]; NARROW_LIMIT],
    links1: &mut [[u16; 2]; NARROW_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
) -> usize {
    let mut prev0: u16 = 0;
    for &(head, tail) in f_all {
        if tail == 0 {
            continue;
        }
        links0[usize::from(prev0)][1] = head;
        links0[usize::from(head)][0] = prev0;
        prev0 = tail;
    }
    links0[usize::from(prev0)][1] = 0;
    links0[0][0] = prev0;

    let r16 = r as u16;
    links1[0] = [r16, 1];
    links1[1][0] = 0;
    links1[usize::from(r16)][1] = 0;

    let (ivs, nivs) = anchor_intervals(geom);
    let mut cuts = [0u32; 4];
    let mut ncuts = 0usize;
    for &(lo, hi) in &ivs[..nivs] {
        if lo > 0 && lo < n {
            cuts[ncuts] = lo;
            ncuts += 1;
        }
        if hi > 0 && hi < n {
            cuts[ncuts] = hi;
            ncuts += 1;
        }
    }

    let mut next_id: u16 = (r + 1) as u16;

    for &p in &cuts[..ncuts] {
        let j = run_pos.partition_point(|&x| x <= p) - 1;
        let mut cur = (j + 1) as u16;
        let mut pos = run_pos[j];
        loop {
            let w = u32::from(widths[usize::from(cur)]);
            if pos + w > p {
                break;
            }
            pos += w;
            cur = links1[usize::from(cur)][1];
        }
        if pos < p {
            split_node_at_u16(cur, p - pos, &mut next_id, links0, links1, widths, words);
        }
    }

    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        let mut cur = f_all[c].0;
        let mut pos = starts[c];
        loop {
            let w = u32::from(widths[usize::from(cur)]);
            if pos + w > p {
                break;
            }
            pos += w;
            cur = links0[usize::from(cur)][1];
        }
        if pos < p {
            split_node_at_u16(cur, p - pos, &mut next_id, links0, links1, widths, words);
        }
    }

    let mut s0_ht = [(0u16, 0u16); 2];
    for (idx, &(lo, hi)) in ivs[..nivs].iter().enumerate() {
        let c = starts.partition_point(|&s| s <= lo).saturating_sub(1);
        let mut cur = f_all[c].0;
        let mut pos = starts[c];
        while pos < lo {
            pos += u32::from(widths[usize::from(cur)]);
            cur = links0[usize::from(cur)][1];
        }
        let head = cur;
        loop {
            let w = u32::from(widths[usize::from(cur)]);
            pos += w;
            if pos == hi {
                break;
            }
            cur = links0[usize::from(cur)][1];
        }
        s0_ht[idx] = (head, cur);
    }
    let mut after0: u16 = 0;
    for &(head, tail) in &s0_ht[..nivs] {
        splice_range_to_front_u16(links0, head, tail, after0);
        after0 = tail;
    }

    let mut s1_ht = [(0u16, 0u16); 2];
    for (idx, &(lo, hi)) in ivs[..nivs].iter().enumerate() {
        let jl = run_pos.partition_point(|&x| x <= lo) - 1;
        let mut cur = (jl + 1) as u16;
        let mut pos = run_pos[jl];
        while pos < lo {
            pos += u32::from(widths[usize::from(cur)]);
            cur = links1[usize::from(cur)][1];
        }
        let head = cur;
        let target = hi - 1;
        let jh = run_pos.partition_point(|&x| x <= target) - 1;
        let mut cur_t = (jh + 1) as u16;
        let mut pos_t = run_pos[jh];
        loop {
            let w = u32::from(widths[usize::from(cur_t)]);
            if pos_t + w >= hi {
                break;
            }
            pos_t += w;
            cur_t = links1[usize::from(cur_t)][1];
        }
        s1_ht[idx] = (head, cur_t);
    }
    let mut after1: u16 = 0;
    for &(head, tail) in &s1_ht[..nivs] {
        splice_range_to_front_u16(links1, head, tail, after1);
        after1 = tail;
    }

    usize::from(next_id - 1)
}

#[allow(clippy::too_many_arguments)]
fn surgical_conjugate_u32(
    r: usize,
    run_pos: &[u32],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    f_all: &[(u32, u32); 256],
    links0: &mut [[u32; 2]; WIDE_LIMIT],
    links1: &mut [[u32; 2]; WIDE_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
) -> usize {
    let mut prev0: u32 = 0;
    for &(head, tail) in f_all {
        if tail == 0 {
            continue;
        }
        links0[(prev0 as usize) & WIDE_MASK][1] = head;
        links0[(head as usize) & WIDE_MASK][0] = prev0;
        prev0 = tail;
    }
    links0[(prev0 as usize) & WIDE_MASK][1] = 0;
    links0[0][0] = prev0;

    let r32 = r as u32;
    links1[0] = [r32, 1];
    links1[1][0] = 0;
    links1[(r32 as usize) & WIDE_MASK][1] = 0;

    let (ivs, nivs) = anchor_intervals(geom);
    let mut cuts = [0u32; 4];
    let mut ncuts = 0usize;
    for &(lo, hi) in &ivs[..nivs] {
        if lo > 0 && lo < n {
            cuts[ncuts] = lo;
            ncuts += 1;
        }
        if hi > 0 && hi < n {
            cuts[ncuts] = hi;
            ncuts += 1;
        }
    }

    let mut next_id: u32 = (r + 1) as u32;

    for &p in &cuts[..ncuts] {
        let j = run_pos.partition_point(|&x| x <= p) - 1;
        let mut cur = (j + 1) as u32;
        let mut pos = run_pos[j];
        loop {
            let w = u32::from(widths[(cur as usize) & WIDE_MASK]);
            if pos + w > p {
                break;
            }
            pos += w;
            cur = links1[(cur as usize) & WIDE_MASK][1];
        }
        if pos < p {
            split_node_at_u32(cur, p - pos, &mut next_id, links0, links1, widths, words);
        }
    }

    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        let mut cur = f_all[c].0;
        let mut pos = starts[c];
        loop {
            let w = u32::from(widths[(cur as usize) & WIDE_MASK]);
            if pos + w > p {
                break;
            }
            pos += w;
            cur = links0[(cur as usize) & WIDE_MASK][1];
        }
        if pos < p {
            split_node_at_u32(cur, p - pos, &mut next_id, links0, links1, widths, words);
        }
    }

    let mut s0_ht = [(0u32, 0u32); 2];
    for (idx, &(lo, hi)) in ivs[..nivs].iter().enumerate() {
        let c = starts.partition_point(|&s| s <= lo).saturating_sub(1);
        let mut cur = f_all[c].0;
        let mut pos = starts[c];
        while pos < lo {
            pos += u32::from(widths[(cur as usize) & WIDE_MASK]);
            cur = links0[(cur as usize) & WIDE_MASK][1];
        }
        let head = cur;
        loop {
            let w = u32::from(widths[(cur as usize) & WIDE_MASK]);
            pos += w;
            if pos == hi {
                break;
            }
            cur = links0[(cur as usize) & WIDE_MASK][1];
        }
        s0_ht[idx] = (head, cur);
    }
    let mut after0: u32 = 0;
    for &(head, tail) in &s0_ht[..nivs] {
        splice_range_to_front_u32(links0, head, tail, after0);
        after0 = tail;
    }

    let mut s1_ht = [(0u32, 0u32); 2];
    for (idx, &(lo, hi)) in ivs[..nivs].iter().enumerate() {
        let jl = run_pos.partition_point(|&x| x <= lo) - 1;
        let mut cur = (jl + 1) as u32;
        let mut pos = run_pos[jl];
        while pos < lo {
            pos += u32::from(widths[(cur as usize) & WIDE_MASK]);
            cur = links1[(cur as usize) & WIDE_MASK][1];
        }
        let head = cur;
        let target = hi - 1;
        let jh = run_pos.partition_point(|&x| x <= target) - 1;
        let mut cur_t = (jh + 1) as u32;
        let mut pos_t = run_pos[jh];
        loop {
            let w = u32::from(widths[(cur_t as usize) & WIDE_MASK]);
            if pos_t + w >= hi {
                break;
            }
            pos_t += w;
            cur_t = links1[(cur_t as usize) & WIDE_MASK][1];
        }
        s1_ht[idx] = (head, cur_t);
    }
    let mut after1: u32 = 0;
    for &(head, tail) in &s1_ht[..nivs] {
        splice_range_to_front_u32(links1, head, tail, after1);
        after1 = tail;
    }

    (next_id - 1) as usize
}

/// Zero-bounds-check register-carried `K=1` elimination on fixed `[T; 262144]` wide `u32` SoA.
fn eliminate_fixed_u32_64<const SPIRALS: bool>(
    links0: &mut [[u32; 2]; WIDE_LIMIT],
    links1: &mut [[u32; 2]; WIDE_LIMIT],
    widths: &mut [u16; WIDE_LIMIT],
    words: &mut [u64; WIDE_LIMIT],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    if left == 0 {
        return (0, 0);
    }
    let mut steps = 0u64;
    let mut spirals = 0u64;

    let mut x = links0[0][0];
    let mut y = links1[0][0];
    let mut aw = u32::from(widths[(x as usize) & WIDE_MASK]);
    let mut bw = u32::from(widths[(y as usize) & WIDE_MASK]);
    let mut wx = words[(x as usize) & WIDE_MASK];
    let mut wy = words[(y as usize) & WIDE_MASK];

    while left > 0 {
        let xu = (x as usize) & WIDE_MASK;
        let yu = (y as usize) & WIDE_MASK;
        if SPIRALS && x != y {
            if aw > bw && links1[yu][0] == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power64_fast(short_rules, long_rules, wx, q);
                wy = join64_fast(short_rules, long_rules, wy, tail);
                words[yu] = wy;
                aw -= q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && links0[xu][0] == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power64_fast(short_rules, long_rules, wy, q);
                wx = join64_fast(short_rules, long_rules, head, wx);
                words[xu] = wx;
                bw -= q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        steps += 1;
        if x == y {
            left -= aw;
            let nx = links0[xu][0];
            let ny = links1[xu][0];
            x = nx;
            y = ny;
            if left > 0 {
                let nxu = (x as usize) & WIDE_MASK;
                let nyu = (y as usize) & WIDE_MASK;
                aw = u32::from(widths[nxu]);
                bw = u32::from(widths[nyu]);
                wx = words[nxu];
                wy = words[nyu];
            }
            continue;
        }

        let joined = join64_fast(short_rules, long_rules, wy, wx);
        if aw < bw {
            left -= aw;
            bw -= aw;
            let px0 = links0[xu][0];
            if px0 == y {
                wx = joined;
                continue;
            }
            let ny0 = links0[yu][1];
            links0[xu] = [y, ny0];
            links0[yu][1] = x;
            links0[(ny0 as usize) & WIDE_MASK][0] = x;
            words[xu] = joined;
            widths[xu] = aw as u16;
            x = px0;
            let nxu = (x as usize) & WIDE_MASK;
            aw = u32::from(widths[nxu]);
            wx = words[nxu];
        } else if aw > bw {
            left -= bw;
            aw -= bw;
            let py1 = links1[yu][0];
            if py1 == x {
                wy = joined;
                continue;
            }
            let nx1 = links1[xu][1];
            links1[yu] = [x, nx1];
            links1[xu][1] = y;
            links1[(nx1 as usize) & WIDE_MASK][0] = y;
            words[yu] = joined;
            widths[yu] = bw as u16;
            y = py1;
            let nyu = (y as usize) & WIDE_MASK;
            bw = u32::from(widths[nyu]);
            wy = words[nyu];
        } else {
            left -= aw;
            let px0 = links0[xu][0];
            let py1 = links1[yu][0];
            words[xu] = joined;
            widths[xu] = aw as u16;
            if px0 == y {
                let py0 = links0[yu][0];
                links0[(py0 as usize) & WIDE_MASK][1] = x;
                links0[xu][0] = py0;
                wx = joined;
                y = py1;
                if left > 0 {
                    let nyu = (y as usize) & WIDE_MASK;
                    bw = u32::from(widths[nyu]);
                    wy = words[nyu];
                }
            } else {
                let [py0, ny0] = links0[yu];
                links0[xu] = [py0, ny0];
                links0[(py0 as usize) & WIDE_MASK][1] = x;
                links0[(ny0 as usize) & WIDE_MASK][0] = x;
                x = px0;
                y = py1;
                if left > 0 {
                    let nxu = (x as usize) & WIDE_MASK;
                    let nyu = (y as usize) & WIDE_MASK;
                    aw = u32::from(widths[nxu]);
                    bw = u32::from(widths[nyu]);
                    wx = words[nxu];
                    wy = words[nyu];
                }
            }
        }
    }

    links0[0][0] = x;
    links0[(x as usize) & WIDE_MASK][1] = 0;
    links1[0][0] = y;
    links1[(y as usize) & WIDE_MASK][1] = 0;

    (steps, spirals)
}

#[inline]
fn assign_bottom_fixed_u32(
    links1: &mut [[u32; 2]; WIDE_LIMIT],
    widths: &[u16; WIDE_LIMIT],
    rows: u32,
) {
    let mut first = links1[0][1];
    let mut last = links1[0][0];
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let fu = (first as usize) & WIDE_MASK;
        let lu = (last as usize) & WIDE_MASK;
        let next = links1[fu][1];
        let prev = links1[lu][0];
        let wf = u32::from(widths[fu]);
        hi -= u32::from(widths[lu]);
        links1[fu][0] = lo;
        links1[lu][0] = hi;
        lo += wf;
        if next == last {
            debug_assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        let fu = (first as usize) & WIDE_MASK;
        links1[fu][0] = lo;
        lo += u32::from(widths[fu]);
    }
    debug_assert_eq!(lo, hi);
}

/// `v5h_fused_surgical`: Fused Pass-1a `maximal` -> fixed SoA linking (`u16` narrow for
/// `r < 65_516`, `u32` wide for `65_516 <= r < 262_120`, both zero-bounds-check) +
/// O(2-bucket) surgical conjugation (eliminating Phase-2 `tbl` on 100% of Open blocks!) +
/// zero-tail-write register-carried `elim` + in-place `links1->bottom` + `extend_from_within` `mat`.
pub fn construct_v5h_fused_surgical(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5OptScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_and_link_v5h(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest, fused_link)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let b_len = n as u32 - geom.m as u32;

    match fused_link {
        FusedLink::Narrow(f_all) => {
            let t_tbl0 = Instant::now();
            let initial_nodes = surgical_conjugate_u16(
                disc.r,
                &scratch.base.run_pos,
                &disc.starts,
                n as u32,
                geom,
                &f_all,
                &mut scratch.links0,
                &mut scratch.links1,
                &mut scratch.widths,
                &mut scratch.words,
            );
            scratch.base.short_rules.clear();
            scratch.base.long_rules.clear();
            let t_tbl1 = Instant::now();
            timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

            let t_prop0 = Instant::now();
            let (steps, spirals) = if widest > CERTIFIED_WIDTH {
                eliminate_fixed_u16_64::<true>(
                    &mut scratch.links0,
                    &mut scratch.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            } else {
                eliminate_fixed_u16_64::<false>(
                    &mut scratch.links0,
                    &mut scratch.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            };
            let t_elim1 = Instant::now();
            let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

            let rules_count =
                (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
            assign_bottom_fixed(&mut scratch.links1, &scratch.widths, geom.m as u32);

            rep.n = n;
            rep.mark = geom.mark;
            rep.bits = geom.bits;
            rep.l3 = geom.l3;
            rep.r3 = geom.r3;
            rep.edges.resize(geom.m, 0);
            rep.extra.clear();
            rep.spans.clear();
            rep.spelling.clear();

            scratch.base.memo.clear();
            scratch
                .base
                .memo
                .resize(scratch.base.long_rules.len(), u32::MAX);
            scratch.inline_keys.fill(0);
            scratch.short_lens.fill(0);
            scratch.pairs.fill(0);
            scratch.contents.fill(0);

            let bits = geom.bits;
            let code_cap = geom.code_cap as u32;
            let mut wide_edges = false;
            let mut surviving_nodes = 0u64;
            let mut k = 0usize;
            let mut id = scratch.links0[0][1];
            while id != 0 {
                surviving_nodes += 1;
                let idu = usize::from(id);
                let w = usize::from(scratch.widths[idu]);
                let [blo, bhi] = scratch.links1[idu];
                let dst = u32::from(blo) | (u32::from(bhi) << 16);
                let handle = scratch.words[idu];
                let code = intern_v5g(
                    handle,
                    &scratch.base.short_rules,
                    &scratch.base.long_rules,
                    &mut scratch.inline_keys,
                    &mut scratch.inline_codes,
                    &mut scratch.short_keys,
                    &mut scratch.short_lens,
                    &mut scratch.short_codes,
                    &mut scratch.base.memo,
                    &mut scratch.pairs,
                    &mut scratch.contents,
                    &mut scratch.base.stack,
                    &mut scratch.base.rel_memos,
                    rep,
                );
                if !wide_edges && code >= code_cap {
                    wide_edges = true;
                    rep.extra.resize(geom.m, 0);
                    let mask = (1u32 << bits) - 1;
                    for i in 0..k {
                        let edge = rep.edges[i];
                        rep.extra[i] = edge >> bits;
                        rep.edges[i] = edge & mask;
                    }
                }
                if !wide_edges {
                    let shifted = code << bits;
                    for (slot, dst_i) in rep.edges[k..k + w].iter_mut().zip(dst..) {
                        *slot = shifted | dst_i;
                    }
                } else {
                    for j in 0..w {
                        rep.edges[k + j] = dst + j as u32;
                        rep.extra[k + j] = code;
                    }
                }
                k += w;
                id = scratch.links0[idu][1];
            }
            debug_assert_eq!(k, geom.m);

            let t_prop1 = Instant::now();
            let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
            timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

            let t_pad0 = Instant::now();
            rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
            timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

            let active_nodes = initial_nodes + 1;
            let topo_len_bytes = active_nodes * 18;
            let cache_bytes =
                INLINE_SLOTS * 12 + SHORT_SLOTS * 21 + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
            let peak_scratch_bytes = topo_len_bytes
                + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
                + scratch.base.memo.len() * 4
                + cache_bytes;
            let wide_cap = if scratch.wide.is_some() {
                WIDE_LIMIT * 16
            } else {
                0
            };
            let peak_cap_bytes = NARROW_LIMIT * 8
                + WIDE_LIMIT * 10
                + wide_cap
                + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
                + scratch.base.memo.capacity() * 4
                + cache_bytes;

            scratch.last_detail = V5Detail {
                initial_nodes: initial_nodes as u64,
                steps,
                spirals,
                rules: rules_count,
                surviving_nodes,
                elim_ns,
                mat_ns,
                peak_scratch_cap_bytes: peak_cap_bytes,
            };

            Ok(ConstructStats {
                timings,
                peak_scratch_bytes,
                declined: false,
                singleton_steps: steps,
                multi_nodes: rules_count,
                pieces: surviving_nodes,
                levels: spirals,
            })
        }
        FusedLink::Wide(f_all) => {
            let wide = scratch.wide.as_mut().expect("wide initialized in Pass 1a");
            let t_tbl0 = Instant::now();
            let initial_nodes = surgical_conjugate_u32(
                disc.r,
                &scratch.base.run_pos,
                &disc.starts,
                n as u32,
                geom,
                &f_all,
                &mut wide.links0,
                &mut wide.links1,
                &mut scratch.widths,
                &mut scratch.words,
            );
            scratch.base.short_rules.clear();
            scratch.base.long_rules.clear();
            let t_tbl1 = Instant::now();
            timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

            let t_prop0 = Instant::now();
            let (steps, spirals) = if widest > CERTIFIED_WIDTH {
                eliminate_fixed_u32_64::<true>(
                    &mut wide.links0,
                    &mut wide.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            } else {
                eliminate_fixed_u32_64::<false>(
                    &mut wide.links0,
                    &mut wide.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            };
            let t_elim1 = Instant::now();
            let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

            let rules_count =
                (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
            assign_bottom_fixed_u32(&mut wide.links1, &scratch.widths, geom.m as u32);

            rep.n = n;
            rep.mark = geom.mark;
            rep.bits = geom.bits;
            rep.l3 = geom.l3;
            rep.r3 = geom.r3;
            rep.edges.resize(geom.m, 0);
            rep.extra.clear();
            rep.spans.clear();
            rep.spelling.clear();

            scratch.base.memo.clear();
            scratch
                .base
                .memo
                .resize(scratch.base.long_rules.len(), u32::MAX);
            scratch.inline_keys.fill(0);
            scratch.short_lens.fill(0);
            scratch.pairs.fill(0);
            scratch.contents.fill(0);

            let bits = geom.bits;
            let code_cap = geom.code_cap as u32;
            let mut wide_edges = false;
            let mut surviving_nodes = 0u64;
            let mut k = 0usize;
            let mut id = wide.links0[0][1];
            while id != 0 {
                surviving_nodes += 1;
                let idu = (id as usize) & WIDE_MASK;
                let w = usize::from(scratch.widths[idu]);
                let dst = wide.links1[idu][0];
                let handle = scratch.words[idu];
                let code = intern_v5g(
                    handle,
                    &scratch.base.short_rules,
                    &scratch.base.long_rules,
                    &mut scratch.inline_keys,
                    &mut scratch.inline_codes,
                    &mut scratch.short_keys,
                    &mut scratch.short_lens,
                    &mut scratch.short_codes,
                    &mut scratch.base.memo,
                    &mut scratch.pairs,
                    &mut scratch.contents,
                    &mut scratch.base.stack,
                    &mut scratch.base.rel_memos,
                    rep,
                );
                if !wide_edges && code >= code_cap {
                    wide_edges = true;
                    rep.extra.resize(geom.m, 0);
                    let mask = (1u32 << bits) - 1;
                    for i in 0..k {
                        let edge = rep.edges[i];
                        rep.extra[i] = edge >> bits;
                        rep.edges[i] = edge & mask;
                    }
                }
                if !wide_edges {
                    let shifted = code << bits;
                    for (slot, dst_i) in rep.edges[k..k + w].iter_mut().zip(dst..) {
                        *slot = shifted | dst_i;
                    }
                } else {
                    for j in 0..w {
                        rep.edges[k + j] = dst + j as u32;
                        rep.extra[k + j] = code;
                    }
                }
                k += w;
                id = wide.links0[idu][1];
            }
            debug_assert_eq!(k, geom.m);

            let t_prop1 = Instant::now();
            let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
            timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

            let t_pad0 = Instant::now();
            rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
            timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

            let active_nodes = initial_nodes + 1;
            let topo_len_bytes = active_nodes * 26;
            let cache_bytes =
                INLINE_SLOTS * 12 + SHORT_SLOTS * 21 + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
            let peak_scratch_bytes = topo_len_bytes
                + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
                + scratch.base.memo.len() * 4
                + cache_bytes;
            let peak_cap_bytes = NARROW_LIMIT * 8
                + WIDE_LIMIT * 26
                + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
                + scratch.base.memo.capacity() * 4
                + cache_bytes;

            scratch.last_detail = V5Detail {
                initial_nodes: initial_nodes as u64,
                steps,
                spirals,
                rules: rules_count,
                surviving_nodes,
                elim_ns,
                mat_ns,
                peak_scratch_cap_bytes: peak_cap_bytes,
            };

            Ok(ConstructStats {
                timings,
                peak_scratch_bytes,
                declined: false,
                singleton_steps: steps,
                multi_nodes: rules_count,
                pieces: surviving_nodes,
                levels: spirals,
            })
        }
        FusedLink::None => {
            // Fallback for rare blocks with `widest > 65_535` or `records.len() >= 262_120`
            // (never hit on admitted Open Wikidata blocks).
            crate::v5_multisentinel::construct_v5a_soa_k1(
                records,
                n,
                orig_ptr,
                enforce_guard,
                &mut scratch.base,
                rep,
            )
        }
    }
}

/// Direct-to-spelling expansion that also records `short_rules` (`8..15 B`) relative offsets
/// (tagged with bit 31 in `rel_memos`) when `use_short_memo` is true.
#[allow(clippy::too_many_arguments)]
fn expand64_direct_within_sm(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    short_memo: &[u32],
    use_short_memo: bool,
    spelling: &mut Vec<u8>,
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    let base_start = spelling.len();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE64) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            spelling.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK64) as usize;
            let len = ((h >> LEN_SHIFT64) & LEN_MASK64) as usize;
            if len <= 15 {
                if use_short_memo && short_memo[id] == u32::MAX {
                    rel_memos.push((
                        (id as u32) | 0x8000_0000,
                        (spelling.len() - base_start) as u32,
                    ));
                }
                let r = short_rules[id];
                let b0 = r[0].to_le_bytes();
                let b1 = r[1].to_le_bytes();
                spelling.extend_from_slice(&b0);
                spelling.extend_from_slice(&b1[..len - 8]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    spelling.extend_from_within(s..s + len);
                } else {
                    rel_memos.push((id as u32, (spelling.len() - base_start) as u32));
                    let r = long_rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5h_dag(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    inline_keys: &mut [u64; INLINE_SLOTS],
    inline_codes: &mut [u32; INLINE_SLOTS],
    short_keys: &mut [[u64; 2]; SHORT_SLOTS],
    short_lens: &mut [u8; SHORT_SLOTS],
    short_codes: &mut [u32; SHORT_SLOTS],
    memo: &mut [u32],
    short_memo: &mut [u32],
    use_short_memo: bool,
    pairs: &mut [u32; 2 * PAIR_SLOTS],
    contents: &mut [u32; CONTENT_SLOTS],
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
    inherit_hits: &mut usize,
    inherit_bytes: &mut usize,
) -> u32 {
    if (handle & TAG_RULE64) == 0 {
        let slot =
            ((handle.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 51) as usize & (INLINE_SLOTS - 1);
        if inline_keys[slot] == handle {
            return inline_codes[slot];
        }
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(&buf[..len]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        inline_keys[slot] = handle;
        inline_codes[slot] = c;
        return c;
    }

    let id = (handle & ID_MASK64) as u32;
    let len = ((handle >> LEN_SHIFT64) & LEN_MASK64) as usize;

    if len <= 15 {
        let r = short_rules[id as usize];
        let h = r[0].wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ r[1].rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let slot = ((h ^ (h >> 30)) as usize) & (SHORT_SLOTS - 1);
        if short_lens[slot] == len as u8 && short_keys[slot] == r {
            return short_codes[slot];
        }
        let start = if use_short_memo && short_memo[id as usize] != u32::MAX {
            *inherit_hits += 1;
            *inherit_bytes += len;
            short_memo[id as usize]
        } else {
            let s = rep.spelling.len() as u32;
            let b0 = r[0].to_le_bytes();
            let b1 = r[1].to_le_bytes();
            rep.spelling.extend_from_slice(&b0);
            rep.spelling.extend_from_slice(&b1[..len - 8]);
            if use_short_memo {
                short_memo[id as usize] = s;
            }
            s
        };
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        short_keys[slot] = r;
        short_lens[slot] = len as u8;
        short_codes[slot] = c;
        return c;
    }

    let pkey = id + 1;
    let pslot = 2 * ((pkey.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == pkey {
        return pairs[pslot + 1];
    }

    let m = memo[id as usize];
    let code = if m != u32::MAX {
        *inherit_hits += 1;
        *inherit_bytes += len;
        let start = m as usize;
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let found = if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == len && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            prev - 1
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(m));
            contents[cslot] = c + 1;
            c
        }
    } else {
        let start = rep.spelling.len();
        expand64_direct_within_sm(
            handle,
            short_rules,
            long_rules,
            memo,
            short_memo,
            use_short_memo,
            &mut rep.spelling,
            stack,
            rel_memos,
        );
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let mut hit: Option<(u32, u32)> = None;
        if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32;
            if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                hit = Some((prev - 1, os));
            }
        }
        let (c, base_start) = if let Some((old_code, old_start)) = hit {
            rep.spelling.truncate(start);
            (old_code, old_start)
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | (start as u64));
            contents[cslot] = c + 1;
            (c, start as u32)
        };
        for &(sub_id, rel_off) in rel_memos.iter() {
            if (sub_id & 0x8000_0000) != 0 {
                short_memo[(sub_id & 0x7FFF_FFFF) as usize] = base_start + rel_off;
            } else {
                memo[sub_id as usize] = base_start + rel_off;
            }
        }
        c
    };

    pairs[pslot] = pkey;
    pairs[pslot + 1] = code;
    code
}

/// Materialize collected bands `scratch.band_buf` (`(k, w, dst, handle)`) in `order` into `rep`.
fn materialize_v5h_ordered(
    order: V5MatOrder,
    geom: AnchorGeom,
    scratch: &mut V5OptScratch,
    rep: &mut FlatSpanMap,
) {
    let use_short_memo = matches!(order, V5MatOrder::TopDownShortMemo | V5MatOrder::TopDownHot);
    if use_short_memo {
        scratch.short_memo.clear();
        scratch
            .short_memo
            .resize(scratch.base.short_rules.len(), u32::MAX);
    }
    let nb = scratch.band_buf.len();
    scratch.band_order.clear();
    scratch.band_order.extend(0..nb as u32);
    let band_buf = &scratch.band_buf;
    match order {
        V5MatOrder::TopDown | V5MatOrder::TopDownShortMemo => {
            scratch.band_order.sort_unstable_by(|&a, &b| {
                let la = hlen64(band_buf[a as usize].3);
                let lb = hlen64(band_buf[b as usize].3);
                lb.cmp(&la).then_with(|| a.cmp(&b))
            });
        }
        V5MatOrder::TopDownHot => {
            scratch.band_order.sort_unstable_by(|&a, &b| {
                let (_, wa, _, ha) = band_buf[a as usize];
                let (_, wb, _, hb) = band_buf[b as usize];
                (wb >= 2)
                    .cmp(&(wa >= 2))
                    .then_with(|| hlen64(hb).cmp(&hlen64(ha)))
                    .then_with(|| a.cmp(&b))
            });
        }
        V5MatOrder::BandOrder => {}
    }

    scratch.band_codes.resize(nb, 0);
    let mut ih = 0usize;
    let mut ib = 0usize;
    let mut max_code = 0u32;
    for idx_pos in 0..nb {
        let bi = scratch.band_order[idx_pos] as usize;
        let handle = scratch.band_buf[bi].3;
        let code = intern_v5h_dag(
            handle,
            &scratch.base.short_rules,
            &scratch.base.long_rules,
            &mut scratch.inline_keys,
            &mut scratch.inline_codes,
            &mut scratch.short_keys,
            &mut scratch.short_lens,
            &mut scratch.short_codes,
            &mut scratch.base.memo,
            &mut scratch.short_memo,
            use_short_memo,
            &mut scratch.pairs,
            &mut scratch.contents,
            &mut scratch.base.stack,
            &mut scratch.base.rel_memos,
            rep,
            &mut ih,
            &mut ib,
        );
        scratch.band_codes[bi] = code;
        if code > max_code {
            max_code = code;
        }
    }
    scratch.dag_inherit_hits = ih;
    scratch.dag_inherit_bytes = ib;

    let bits = geom.bits;
    let wide_edges = max_code >= geom.code_cap as u32;
    if !wide_edges {
        for (bi, &(k, w, dst, _)) in scratch.band_buf.iter().enumerate() {
            let shifted = scratch.band_codes[bi] << bits;
            let k = k as usize;
            let w = w as usize;
            for (slot, dst_i) in rep.edges[k..k + w].iter_mut().zip(dst..) {
                *slot = shifted | dst_i;
            }
        }
    } else {
        rep.extra.resize(geom.m, 0);
        for (bi, &(k, w, dst, _)) in scratch.band_buf.iter().enumerate() {
            let code = scratch.band_codes[bi];
            let k = k as usize;
            let w = w as usize;
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
    }
}

/// Paid `v5h_fused_surgical` parameterized by `V5MatOrder` (`BandOrder` = verbatim control;
/// `TopDown`, `TopDownShortMemo`, `TopDownHot` = zero-search DAG span inheritance).
pub fn construct_v5h_with_order(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    order: V5MatOrder,
    scratch: &mut V5OptScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    if order == V5MatOrder::BandOrder {
        scratch.dag_inherit_hits = 0;
        scratch.dag_inherit_bytes = 0;
        return construct_v5h_fused_surgical(records, n, orig_ptr, enforce_guard, scratch, rep);
    }

    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_and_link_v5h(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest, fused_link)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let b_len = n as u32 - geom.m as u32;

    match fused_link {
        FusedLink::Narrow(f_all) => {
            let t_tbl0 = Instant::now();
            let initial_nodes = surgical_conjugate_u16(
                disc.r,
                &scratch.base.run_pos,
                &disc.starts,
                n as u32,
                geom,
                &f_all,
                &mut scratch.links0,
                &mut scratch.links1,
                &mut scratch.widths,
                &mut scratch.words,
            );
            let t_tbl1 = Instant::now();
            timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

            let t_prop0 = Instant::now();
            scratch.base.short_rules.clear();
            scratch.base.long_rules.clear();
            let (steps, spirals) = if widest > CERTIFIED_WIDTH {
                eliminate_fixed_u16_64::<true>(
                    &mut scratch.links0,
                    &mut scratch.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            } else {
                eliminate_fixed_u16_64::<false>(
                    &mut scratch.links0,
                    &mut scratch.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            };
            let t_elim1 = Instant::now();
            let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;
            let rules_count =
                (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
            assign_bottom_fixed(&mut scratch.links1, &scratch.widths, geom.m as u32);

            rep.n = n;
            rep.mark = geom.mark;
            rep.bits = geom.bits;
            rep.l3 = geom.l3;
            rep.r3 = geom.r3;
            rep.edges.resize(geom.m, 0);
            rep.extra.clear();
            rep.spans.clear();
            rep.spelling.clear();

            scratch.base.memo.clear();
            scratch
                .base
                .memo
                .resize(scratch.base.long_rules.len(), u32::MAX);
            scratch.inline_keys.fill(0);
            scratch.short_lens.fill(0);
            scratch.pairs.fill(0);
            scratch.contents.fill(0);

            scratch.band_buf.clear();
            let mut k = 0u32;
            let mut id = scratch.links0[0][1];
            while id != 0 {
                let idu = usize::from(id);
                let w = u32::from(scratch.widths[idu]);
                let [blo, bhi] = scratch.links1[idu];
                let dst = u32::from(blo) | (u32::from(bhi) << 16);
                let handle = scratch.words[idu];
                scratch.band_buf.push((k, w, dst, handle));
                k += w;
                id = scratch.links0[idu][1];
            }
            debug_assert_eq!(k as usize, geom.m);
            let surviving_nodes = scratch.band_buf.len() as u64;

            materialize_v5h_ordered(order, geom, scratch, rep);

            let t_prop1 = Instant::now();
            let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
            timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

            let t_pad0 = Instant::now();
            rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
            timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

            let active_nodes = initial_nodes + 1;
            let topo_len_bytes = active_nodes * 18;
            let cache_bytes =
                INLINE_SLOTS * 12 + SHORT_SLOTS * 21 + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
            let extra_order_bytes = scratch.band_buf.len() * 24
                + scratch.band_order.len() * 4
                + scratch.band_codes.len() * 4
                + if matches!(order, V5MatOrder::TopDownShortMemo | V5MatOrder::TopDownHot) {
                    scratch.short_memo.len() * 4
                } else {
                    0
                };
            let peak_scratch_bytes = topo_len_bytes
                + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
                + scratch.base.memo.len() * 4
                + cache_bytes
                + extra_order_bytes;
            let peak_cap_bytes = NARROW_LIMIT * 26
                + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
                + scratch.base.memo.capacity() * 4
                + cache_bytes
                + scratch.band_buf.capacity() * 24
                + scratch.band_order.capacity() * 4
                + scratch.band_codes.capacity() * 4
                + scratch.short_memo.capacity() * 4;

            scratch.last_detail = V5Detail {
                initial_nodes: initial_nodes as u64,
                steps,
                spirals,
                rules: rules_count,
                surviving_nodes,
                elim_ns,
                mat_ns,
                peak_scratch_cap_bytes: peak_cap_bytes,
            };

            Ok(ConstructStats {
                timings,
                peak_scratch_bytes,
                declined: false,
                singleton_steps: steps,
                multi_nodes: rules_count,
                pieces: surviving_nodes,
                levels: spirals,
            })
        }
        FusedLink::Wide(f_all) => {
            let t_tbl0 = Instant::now();
            let wide = scratch.wide.as_mut().expect("wide links initialized");
            let initial_nodes = surgical_conjugate_u32(
                disc.r,
                &scratch.base.run_pos,
                &disc.starts,
                n as u32,
                geom,
                &f_all,
                &mut wide.links0,
                &mut wide.links1,
                &mut scratch.widths,
                &mut scratch.words,
            );
            let t_tbl1 = Instant::now();
            timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

            let t_prop0 = Instant::now();
            scratch.base.short_rules.clear();
            scratch.base.long_rules.clear();
            let (steps, spirals) = if widest > CERTIFIED_WIDTH {
                eliminate_fixed_u32_64::<true>(
                    &mut wide.links0,
                    &mut wide.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            } else {
                eliminate_fixed_u32_64::<false>(
                    &mut wide.links0,
                    &mut wide.links1,
                    &mut scratch.widths,
                    &mut scratch.words,
                    &mut scratch.base.short_rules,
                    &mut scratch.base.long_rules,
                    b_len,
                )
            };
            let t_elim1 = Instant::now();
            let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;
            let rules_count =
                (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
            assign_bottom_fixed_u32(&mut wide.links1, &scratch.widths, geom.m as u32);

            rep.n = n;
            rep.mark = geom.mark;
            rep.bits = geom.bits;
            rep.l3 = geom.l3;
            rep.r3 = geom.r3;
            rep.edges.resize(geom.m, 0);
            rep.extra.clear();
            rep.spans.clear();
            rep.spelling.clear();

            scratch.base.memo.clear();
            scratch
                .base
                .memo
                .resize(scratch.base.long_rules.len(), u32::MAX);
            scratch.inline_keys.fill(0);
            scratch.short_lens.fill(0);
            scratch.pairs.fill(0);
            scratch.contents.fill(0);

            scratch.band_buf.clear();
            let mut k = 0u32;
            let mut id = wide.links0[0][1];
            while id != 0 {
                let idu = (id as usize) & WIDE_MASK;
                let w = u32::from(scratch.widths[idu]);
                let dst = wide.links1[idu][0];
                let handle = scratch.words[idu];
                scratch.band_buf.push((k, w, dst, handle));
                k += w;
                id = wide.links0[idu][1];
            }
            debug_assert_eq!(k as usize, geom.m);
            let surviving_nodes = scratch.band_buf.len() as u64;

            materialize_v5h_ordered(order, geom, scratch, rep);

            let t_prop1 = Instant::now();
            let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
            timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

            let t_pad0 = Instant::now();
            rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
            timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

            let active_nodes = initial_nodes + 1;
            let topo_len_bytes = active_nodes * 26;
            let cache_bytes =
                INLINE_SLOTS * 12 + SHORT_SLOTS * 21 + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
            let extra_order_bytes = scratch.band_buf.len() * 24
                + scratch.band_order.len() * 4
                + scratch.band_codes.len() * 4
                + if matches!(order, V5MatOrder::TopDownShortMemo | V5MatOrder::TopDownHot) {
                    scratch.short_memo.len() * 4
                } else {
                    0
                };
            let peak_scratch_bytes = topo_len_bytes
                + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
                + scratch.base.memo.len() * 4
                + cache_bytes
                + extra_order_bytes;
            let peak_cap_bytes = NARROW_LIMIT * 8
                + WIDE_LIMIT * 26
                + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
                + scratch.base.memo.capacity() * 4
                + cache_bytes
                + scratch.band_buf.capacity() * 24
                + scratch.band_order.capacity() * 4
                + scratch.band_codes.capacity() * 4
                + scratch.short_memo.capacity() * 4;

            scratch.last_detail = V5Detail {
                initial_nodes: initial_nodes as u64,
                steps,
                spirals,
                rules: rules_count,
                surviving_nodes,
                elim_ns,
                mat_ns,
                peak_scratch_cap_bytes: peak_cap_bytes,
            };

            Ok(ConstructStats {
                timings,
                peak_scratch_bytes,
                declined: false,
                singleton_steps: steps,
                multi_nodes: rules_count,
                pieces: surviving_nodes,
                levels: spirals,
            })
        }
        FusedLink::None => crate::v5_multisentinel::construct_v5a_soa_k1(
            records,
            n,
            orig_ptr,
            enforce_guard,
            &mut scratch.base,
            rep,
        ),
    }
}

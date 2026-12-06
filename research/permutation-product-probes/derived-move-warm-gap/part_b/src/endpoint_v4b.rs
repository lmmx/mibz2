//! `v4b_endpoint_compact`: Compact conjugated labelled endpoint interval-exchange induction
//! for `top_3gram_flat_c32_1lane` (protocol-v4-induction.md Section 5).
//!
//! Four evidenced improvements over `v4a_endpoint_direct`:
//!   1. Branch-and-bound Phase-1 discovery (`discover_top_3gram_bnb`) with early guard bailout.
//!   2. Zero-scatter O(r) exchange builder (L2-resident `f_next` staging, sequential Side-1 linking,
//!      256-entry `cut_bucket` mask + monotone Side-1 cut cursor).
//!   3. 7-byte inline `u64` word handles (eliminating ~62% of arena rule writes) + 16-byte `[u64; 2]`
//!      rules for len >= 8 + `CERTIFIED_WIDTH` spiral specialisation (`eliminate::<false>` on normal blocks).
//!   4. Zero-dead-byte materialisation (`tmp_word` + cross-band `memo`) restoring exact `v2` `dict_B`.
//!
//! Standalone `#![forbid(unsafe_code)]` module under `research/permutation-constructor-probes/top3gram-flat-c32/`.

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, Discovery, FlatSpanMap,
    PhaseTimings, INLINE32, MAX_BLOCK_N,
};
use crate::move_online::{
    write_move_d1_bitset, write_move_d1_btree, write_move_ff1_bitset, MoveOnlineScratch, V4eSink,
};
use crate::open_core::maximal;
use crate::rle::{push_piece, write_rle, Piece, PrimaryRule, RleU8Map, WILD};
use std::time::Instant;

const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

// 64-bit word handle encoding:
//   bit 63 == 0: inline word of length 0..=7 bytes:
//                bits 56..63 = len (0..=7), bits 0..56 = little-endian payload bytes.
//   bit 63 == 1: arena rule (len >= 8):
//                bits 0..28  = rule_id (index into `rules: Vec<[u64; 2]>`, up to 268M rules),
//                bits 28..63 = exact byte length (35 bits, never saturates).
const TAG_RULE: u64 = 1u64 << 63;
const ID_BITS: u32 = 28;
const ID_MASK: u64 = (1u64 << ID_BITS) - 1;
const LEN_SHIFT: u32 = 28;
const LEN_MASK: u64 = (1u64 << 35) - 1;
const INLINE_PAYLOAD_MASK: u64 = (1u64 << 56) - 1;

const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn literal(byte: u8) -> u64 {
    (1u64 << 56) | u64::from(byte)
}

#[inline(always)]
fn handle_len(h: u64) -> u32 {
    if (h & TAG_RULE) == 0 {
        (h >> 56) as u32
    } else {
        ((h >> LEN_SHIFT) & LEN_MASK) as u32
    }
}

/// Compact node traits for `Narrow` (`u16` links, 24 B/node) and `Wide` (`u32` links, 32 B/node).
trait NodeLinks: Copy + Default {
    fn prev0(&self) -> u32;
    fn next0(&self) -> u32;
    fn prev1(&self) -> u32;
    fn next1(&self) -> u32;
    fn set_prev0(&mut self, v: u32);
    fn set_next0(&mut self, v: u32);
    fn set_prev1(&mut self, v: u32);
    fn set_next1(&mut self, v: u32);
    fn width(&self) -> u32;
    fn set_width(&mut self, w: u32);
    fn word(&self) -> u64;
    fn set_word(&mut self, w: u64);
    fn bottom(&self) -> u32;
    fn set_bottom(&mut self, x: u32);
}

#[derive(Clone, Copy, Default)]
pub struct NarrowNode {
    links0: u32,
    links1: u32,
    width: u32,
    word: u64,
}

impl NodeLinks for NarrowNode {
    #[inline(always)]
    fn prev0(&self) -> u32 {
        self.links0 & 0xFFFF
    }
    #[inline(always)]
    fn next0(&self) -> u32 {
        self.links0 >> 16
    }
    #[inline(always)]
    fn prev1(&self) -> u32 {
        self.links1 & 0xFFFF
    }
    #[inline(always)]
    fn next1(&self) -> u32 {
        self.links1 >> 16
    }
    #[inline(always)]
    fn set_prev0(&mut self, v: u32) {
        self.links0 = (self.links0 & 0xFFFF_0000) | v;
    }
    #[inline(always)]
    fn set_next0(&mut self, v: u32) {
        self.links0 = (self.links0 & 0xFFFF) | (v << 16);
    }
    #[inline(always)]
    fn set_prev1(&mut self, v: u32) {
        self.links1 = (self.links1 & 0xFFFF_0000) | v;
    }
    #[inline(always)]
    fn set_next1(&mut self, v: u32) {
        self.links1 = (self.links1 & 0xFFFF) | (v << 16);
    }
    #[inline(always)]
    fn width(&self) -> u32 {
        self.width
    }
    #[inline(always)]
    fn set_width(&mut self, w: u32) {
        self.width = w;
    }
    #[inline(always)]
    fn word(&self) -> u64 {
        self.word
    }
    #[inline(always)]
    fn set_word(&mut self, w: u64) {
        self.word = w;
    }
    #[inline(always)]
    fn bottom(&self) -> u32 {
        self.links1
    }
    #[inline(always)]
    fn set_bottom(&mut self, x: u32) {
        self.links1 = x;
    }
}

#[derive(Clone, Copy, Default)]
pub struct WideNode {
    prev0: u32,
    next0: u32,
    prev1: u32,
    next1: u32,
    width: u32,
    word: u64,
}

impl NodeLinks for WideNode {
    #[inline(always)]
    fn prev0(&self) -> u32 {
        self.prev0
    }
    #[inline(always)]
    fn next0(&self) -> u32 {
        self.next0
    }
    #[inline(always)]
    fn prev1(&self) -> u32 {
        self.prev1
    }
    #[inline(always)]
    fn next1(&self) -> u32 {
        self.next1
    }
    #[inline(always)]
    fn set_prev0(&mut self, v: u32) {
        self.prev0 = v;
    }
    #[inline(always)]
    fn set_next0(&mut self, v: u32) {
        self.next0 = v;
    }
    #[inline(always)]
    fn set_prev1(&mut self, v: u32) {
        self.prev1 = v;
    }
    #[inline(always)]
    fn set_next1(&mut self, v: u32) {
        self.next1 = v;
    }
    #[inline(always)]
    fn width(&self) -> u32 {
        self.width
    }
    #[inline(always)]
    fn set_width(&mut self, w: u32) {
        self.width = w;
    }
    #[inline(always)]
    fn word(&self) -> u64 {
        self.word
    }
    #[inline(always)]
    fn set_word(&mut self, w: u64) {
        self.word = w;
    }
    #[inline(always)]
    fn bottom(&self) -> u32 {
        self.prev1
    }
    #[inline(always)]
    fn set_bottom(&mut self, x: u32) {
        self.prev1 = x;
    }
}

#[derive(Default, Clone, Copy)]
pub struct V4bDetail {
    pub initial_nodes: u64,
    pub steps: u64,
    pub spirals: u64,
    pub rules: u64,
    pub surviving_nodes: u64,
    pub elim_ns: u64,
    pub mat_ns: u64,
    pub peak_scratch_cap_bytes: usize,
}

#[derive(Default)]
pub struct V4bScratch {
    pub(crate) pieces: Vec<Piece>,
    // Phase-1 BnB discovery scratch (packed (c2 << 20) | len2)
    pub two_grams_packed: Vec<Vec<u32>>,
    pub bnb_touched: Vec<u8>,
    // L2-resident Side-0 linking scratch
    pub f_prev_u32: Vec<u32>,
    pub f_next_u32: Vec<u32>,
    // Node arrays (one used per block depending on r + 10 <= 65536)
    pub narrow_nodes: Vec<NarrowNode>,
    pub wide_nodes: Vec<WideNode>,
    // Rule arena: 16 B per rule, only allocated for len >= 8 (~38% of joins!)
    pub rules: Vec<[u64; 2]>,
    // Materialisation scratch
    pub memo: Vec<u32>,
    pub stack: Vec<u64>,
    pub tmp_word: Vec<u8>,
    pub rel_memos: Vec<(u32, u32)>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    pub last_detail: V4bDetail,
}

impl V4bScratch {
    pub fn ensure_init(&mut self) {
        if self.two_grams_packed.len() < 256 {
            self.two_grams_packed.resize_with(256, Vec::new);
        }
    }
}

// ---------------------------------------------------------------------------
// Phase 1: Exact Branch-and-Bound O(r) Top-3-Gram Discovery
// ---------------------------------------------------------------------------

/// Computes exact `(l3, r3)` bit-identically to `discover_top_3gram_from_runs`,
/// using branch-and-bound pruning on `max_2gram[c1]` and early density-guard rejection.
/// Returns `Ok(None)` when `enforce_guard == true` and no 3-gram can satisfy `len3 * 200 >= n`.
pub fn discover_top_3gram_bnb(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
) -> Result<Option<Discovery>, &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    scratch.v4b.ensure_init();

    // Pass 1a: merge maximal L-runs and count bytes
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
    let r = scratch.run_byte.len();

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

    // Pass 1b: collect packed 2-gram entries `(c2 << 20) | len2` per c1, plus `max_2gram[c1]`
    let tg = &mut scratch.v4b.two_grams_packed;
    for v in tg.iter_mut() {
        v.clear();
    }
    let touched = &mut scratch.v4b.bnb_touched;
    touched.clear();
    let mut in_bkt = [0u32; 256];
    let mut max_2gram = [0u32; 256];
    let mut global_max_2gram = 0u32;
    let mut j = 0usize;
    let mut y = 0u32;
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;

    for c2 in 0..256 {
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
        let c1_start = starts[c1];
        let mut y_cur = c1_start;
        let tg_len = tg[c1].len();
        for ti in 0..tg_len {
            let len2 = tg[c1][ti] & 0xF_FFFF;
            let end2 = y_cur + len2;
            if (!found_any && len2 >= best_len) || (found_any && len2 >= best_len) {
                // Binary search run containing y_cur
                let mut rj = run_pos.partition_point(|&p| p <= y_cur) - 1;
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
                    if len3 > best_len || (!found_any && len3 == best_len) || len3 == best_len {
                        // Compute exact lo3 = starts[c0] + sum_{c'<c1} len2(c0, c') + count(c0 in L[c1_start..y_cur])
                        let mut lo3 = starts[c0];
                        for &e in &tg[c0] {
                            let ec = (e >> 20) as usize;
                            if ec >= c1 {
                                break;
                            }
                            lo3 += e & 0xF_FFFF;
                        }
                        if y_cur > c1_start {
                            let mut pj = run_pos.partition_point(|&p| p <= c1_start) - 1;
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
                            best_len = len3;
                            best_lo = lo3;
                            found_any = true;
                        }
                    }
                }
                touched.clear();
            }
            y_cur = end2;
        }
    }

    if !found_any {
        if enforce_guard {
            return Ok(None);
        }
        best_lo = 0;
        best_len = 0;
    }

    Ok(Some(Discovery {
        r,
        starts,
        l3: best_lo,
        r3: best_lo + best_len,
    }))
}

// ---------------------------------------------------------------------------
// Compact Rules + Elimination Engine
// ---------------------------------------------------------------------------

#[inline(always)]
fn join_handles(rules: &mut Vec<[u64; 2]>, left: u64, right: u64) -> u64 {
    if ((left | right) & TAG_RULE) == 0 {
        let ll = (left >> 56) as u32;
        let rl = (right >> 56) as u32;
        let len = ll + rl;
        if len <= 7 {
            let lp = left & INLINE_PAYLOAD_MASK;
            let rp = right & INLINE_PAYLOAD_MASK;
            return (u64::from(len) << 56) | lp | (rp << (8 * ll));
        }
        // 8 <= len <= 14: 15-byte inline rule in `rules`
        let lp = u128::from(left & INLINE_PAYLOAD_MASK);
        let rp = u128::from(right & INLINE_PAYLOAD_MASK);
        let bytes = lp | (rp << (8 * ll));
        let id = rules.len() as u64;
        rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG_RULE | (u64::from(len) << LEN_SHIFT) | id;
    }
    join_handles_slow(rules, left, right)
}

#[inline(never)]
fn join_handles_slow(rules: &mut Vec<[u64; 2]>, left: u64, right: u64) -> u64 {
    if left == 0 {
        return right;
    }
    if right == 0 {
        return left;
    }
    let ll = handle_len(left);
    let rl = handle_len(right);
    let len = ll + rl;
    let id = rules.len() as u64;
    if len <= 15 {
        let lp = inline_u128(rules, left);
        let rp = inline_u128(rules, right);
        let bytes = lp | (rp << (8 * ll));
        rules.push([bytes as u64, (bytes >> 64) as u64]);
    } else {
        rules.push([left, right]);
    }
    TAG_RULE | (u64::from(len) << LEN_SHIFT) | id
}

#[inline(always)]
fn inline_u128(rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG_RULE) == 0 {
        u128::from(h & INLINE_PAYLOAD_MASK)
    } else {
        let r = rules[(h & ID_MASK) as usize];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

fn power_handle(rules: &mut Vec<[u64; 2]>, word: u64, q: u32) -> u64 {
    let (mut acc, mut base, mut e) = (0u64, word, q);
    loop {
        if (e & 1) == 1 {
            acc = if acc == 0 {
                base
            } else {
                join_handles(rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join_handles(rules, base, base);
    }
}

#[inline(always)]
fn cut0<N: NodeLinks>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev0();
    let n = nodes[id as usize].next0();
    nodes[p as usize].set_next0(n);
    nodes[n as usize].set_prev0(p);
}

#[inline(always)]
fn pop_tail0<N: NodeLinks>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev0();
    nodes[p as usize].set_next0(0);
    nodes[0].set_prev0(p);
}

#[inline(always)]
fn pop_tail1<N: NodeLinks>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev1();
    nodes[p as usize].set_next1(0);
    nodes[0].set_prev1(p);
}

#[inline(always)]
fn insert_after0<N: NodeLinks>(nodes: &mut [N], at: u32, id: u32) {
    let n = nodes[at as usize].next0();
    nodes[id as usize].set_prev0(at);
    nodes[id as usize].set_next0(n);
    nodes[at as usize].set_next0(id);
    nodes[n as usize].set_prev0(id);
}

#[inline(always)]
fn insert_after1<N: NodeLinks>(nodes: &mut [N], at: u32, id: u32) {
    let n = nodes[at as usize].next1();
    nodes[id as usize].set_prev1(at);
    nodes[id as usize].set_next1(n);
    nodes[at as usize].set_next1(id);
    nodes[n as usize].set_prev1(id);
}

fn eliminate_loop<N: NodeLinks, const SPIRALS: bool>(
    nodes: &mut [N],
    rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    let mut steps = 0u64;
    let mut spirals = 0u64;
    while left > 0 {
        let x = nodes[0].prev0();
        let y = nodes[0].prev1();
        let aw = nodes[x as usize].width();
        let bw = nodes[y as usize].width();
        if SPIRALS && x != y {
            if aw > bw && nodes[y as usize].prev1() == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power_handle(rules, nodes[x as usize].word(), q);
                let w_new = join_handles(rules, nodes[y as usize].word(), tail);
                nodes[y as usize].set_word(w_new);
                nodes[x as usize].set_width(aw - q * bw);
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && nodes[x as usize].prev0() == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power_handle(rules, nodes[y as usize].word(), q);
                let w_new = join_handles(rules, head, nodes[x as usize].word());
                nodes[x as usize].set_word(w_new);
                nodes[y as usize].set_width(bw - q * aw);
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }
        let w = aw.min(bw);
        left -= w;
        steps += 1;
        if x == y {
            pop_tail0(nodes, x);
            pop_tail1(nodes, x);
            continue;
        }
        let word = join_handles(rules, nodes[y as usize].word(), nodes[x as usize].word());
        if aw <= bw {
            pop_tail0(nodes, x);
            insert_after0(nodes, y, x);
            nodes[x as usize].set_word(word);
            if aw == bw {
                cut0(nodes, y);
                pop_tail1(nodes, y);
            } else {
                nodes[y as usize].set_width(bw - w);
            }
        } else {
            pop_tail1(nodes, y);
            insert_after1(nodes, x, y);
            nodes[y as usize].set_word(word);
            nodes[x as usize].set_width(aw - w);
        }
    }
    (steps, spirals)
}

fn assign_bottom<N: NodeLinks>(nodes: &mut [N], rows: u32) {
    let mut first = nodes[0].next1();
    let mut last = nodes[0].prev1();
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = nodes[first as usize].next1();
        let prev = nodes[last as usize].prev1();
        let wf = nodes[first as usize].width();
        hi -= nodes[last as usize].width();
        nodes[first as usize].set_bottom(lo);
        nodes[last as usize].set_bottom(hi);
        lo += wf;
        if next == last {
            debug_assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        nodes[first as usize].set_bottom(lo);
        lo += nodes[first as usize].width();
    }
    debug_assert_eq!(lo, hi);
}

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> usize {
    let len = bytes.len();
    let (low, high, mid) = if len >= 16 {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(len - 8), part(len / 2 - 4))
    } else {
        let mut buf = [0u8; 16];
        buf[..len].copy_from_slice(bytes);
        let lo = u64::from_le_bytes(buf[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(buf[8..16].try_into().unwrap());
        (lo, hi, 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 30)) as usize
}

/// Expands a `len >= 16` handle into `tmp_word`, using already-committed `memo` offsets
/// in `spelling` and recording unmemoized sub-rules in `rel_memos` for post-dedup memoisation.
fn expand_to_tmp(
    handle: u64,
    rules: &[[u64; 2]],
    memo: &[u32],
    spelling: &[u8],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    tmp_word.clear();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            tmp_word.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK) as usize;
            let len = ((h >> LEN_SHIFT) & LEN_MASK) as usize;
            if len <= 15 {
                let r = rules[id];
                let mut buf = [0u8; 16];
                buf[0..8].copy_from_slice(&r[0].to_le_bytes());
                buf[8..16].copy_from_slice(&r[1].to_le_bytes());
                tmp_word.extend_from_slice(&buf[..len]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    tmp_word.extend_from_slice(&spelling[s..s + len]);
                } else {
                    rel_memos.push((id as u32, tmp_word.len() as u32));
                    let r = rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v4b(
    handle: u64,
    rules: &[[u64; 2]],
    memo: &mut [u32],
    pairs: &mut [u32],
    contents: &mut [u32],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    if (handle & TAG_RULE) == 0 {
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let bytes = &buf[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            if ol == len && &rep.spelling[os..os + ol] == bytes {
                return prev - 1;
            }
        }
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(bytes);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        contents[cslot] = c + 1;
        return c;
    }

    let id = (handle & ID_MASK) as u32;
    let pslot = 2 * ((id.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == id + 1 {
        return pairs[pslot + 1];
    }

    let len = ((handle >> LEN_SHIFT) & LEN_MASK) as usize;
    let code = if len <= 15 {
        let r = rules[id as usize];
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&r[0].to_le_bytes());
        buf[8..16].copy_from_slice(&r[1].to_le_bytes());
        let bytes = &buf[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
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
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(start));
            contents[cslot] = c + 1;
            c
        }
    } else {
        let m = memo[id as usize];
        if m != u32::MAX {
            let start = m as usize;
            let bytes = &rep.spelling[start..start + len];
            let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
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
            expand_to_tmp(
                handle,
                rules,
                memo,
                &rep.spelling,
                stack,
                tmp_word,
                rel_memos,
            );
            let bytes = tmp_word.as_slice();
            let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
            let prev = contents[cslot];
            let mut hit_start: Option<(u32, u32)> = None;
            if prev != 0 {
                let old = (prev - 1) as usize;
                let sp = rep.spans[old];
                let ol = (sp >> 32) as usize;
                let os = sp as u32;
                if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                    hit_start = Some((prev - 1, os));
                }
            }
            let (c, base_start) = if let Some((old_code, old_start)) = hit_start {
                (old_code, old_start)
            } else {
                let start = rep.spelling.len() as u32;
                rep.spelling.extend_from_slice(bytes);
                let c = rep.spans.len() as u32;
                rep.spans.push(((len as u64) << 32) | u64::from(start));
                contents[cslot] = c + 1;
                (c, start)
            };
            for &(sub_id, rel_off) in rel_memos.iter() {
                memo[sub_id as usize] = base_start + rel_off;
            }
            c
        }
    };

    pairs[pslot] = id + 1;
    pairs[pslot + 1] = code;
    code
}

#[allow(clippy::too_many_arguments)]
fn run_v4b_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    nodes: &mut Vec<N>,
    f_prev: &mut Vec<u32>,
    f_next: &mut Vec<u32>,
    rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    rep: &mut FlatSpanMap,
    table_ns: &mut u64,
    prop_ns: &mut u64,
) -> V4bDetail {
    let t_tbl0 = Instant::now();
    let r = run_byte.len();

    // Collect sorted, deduplicated interior cuts of A = [l3, r3) U {orig_ptr}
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

    // 256-entry bucket mask: 1 iff some cut lies inside F-bucket c (at most 4 buckets!)
    let mut cut_bucket = [0u8; 256];
    for &p in &cuts[..ncuts] {
        // Bucket c containing p has starts[c] <= p < starts[c]+counts[c]
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        cut_bucket[c] = 1;
    }

    let max_nodes = r + 2 * ncuts + 2;
    nodes.clear();
    nodes.reserve(max_nodes);
    nodes.push(N::default()); // sentinel 0

    // L2-resident Side-0 staging arrays (4 B each; ~256 KiB total for 65k runs)
    f_prev.clear();
    f_prev.reserve(max_nodes);
    f_prev.push(0);
    f_next.clear();
    f_next.reserve(max_nodes);
    f_next.push(0);

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    // Side 1 is sequential 1..=N; track the <= 2 anchor intervals directly as (head, tail) ranges
    let mut l_a = (0u32, 0u32);
    let mut l_b = (0u32, 0u32);
    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut widest = 0u32;

    // Helper closure for Side-1 sequential/range tracking: store links1 directly as (prev1, next1)
    let mut emit_node = |nodes: &mut Vec<N>,
                         f_prev: &mut Vec<u32>,
                         f_next: &mut Vec<u32>,
                         w: u32,
                         lit: u64,
                         ci: usize,
                         in_a_f: bool,
                         in_a_l: bool| {
        let id = nodes.len() as u32;
        if w > widest {
            widest = w;
        }
        // Side-0 linking in compact L2-resident arrays
        let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
        let prev0 = list0.1;
        if prev0 == 0 {
            list0.0 = id;
        } else {
            f_next[prev0 as usize] = id;
        }
        list0.1 = id;
        f_prev.push(prev0);
        f_next.push(0);

        // Side-1 linking directly on nodes (only 2 active tails: l_a and l_b!)
        let list1 = if in_a_l { &mut l_a } else { &mut l_b };
        let prev1 = list1.1;
        let mut node = N::default();
        node.set_width(w);
        node.set_word(lit);
        node.set_prev1(prev1);
        nodes.push(node);
        if prev1 == 0 {
            list1.0 = id;
        } else {
            nodes[prev1 as usize].set_next1(id);
        }
        list1.1 = id;
    };

    for j in 0..r {
        let u = run_pos[j];
        let u_end = run_pos[j + 1];
        let w = u_end - u;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t = cur_f[ci];
        cur_f[ci] = t + w;
        let lit = literal(c);

        while next_u_cut <= u {
            cut_idx += 1;
            next_u_cut = cuts[cut_idx];
        }

        // Fast path: 99.9%+ of runs have no interior cut on either side
        if u_end <= next_u_cut && cut_bucket[ci] == 0 {
            emit_node(
                nodes,
                f_prev,
                f_next,
                w,
                lit,
                ci,
                geom.is_anchor(t),
                geom.is_anchor(u),
            );
        } else {
            // Check whether any interior cut actually splits (t, t+w) or (u, u+w)
            let mut offs = [0u32; 10];
            let mut noffs = 2usize;
            offs[0] = 0;
            offs[1] = w;
            for &p in &cuts[..ncuts] {
                if p > t && p < t + w {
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
                    nodes,
                    f_prev,
                    f_next,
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
                        nodes,
                        f_prev,
                        f_next,
                        sw,
                        lit,
                        ci,
                        geom.is_anchor(st),
                        geom.is_anchor(su),
                    );
                    prev_o = o;
                }
            }
        }
    }

    // Stitch Side-0 bucket chains in L2-resident f_prev/f_next
    let mut prev0 = 0u32;
    for &(head, tail) in &f_a {
        if tail == 0 {
            continue;
        }
        f_next[prev0 as usize] = head;
        f_prev[head as usize] = prev0;
        prev0 = tail;
    }
    for &(head, tail) in &f_b {
        if tail == 0 {
            continue;
        }
        f_next[prev0 as usize] = head;
        f_prev[head as usize] = prev0;
        prev0 = tail;
    }
    f_next[prev0 as usize] = 0;
    f_prev[0] = prev0;

    // One sequential copy of Side-0 links from L2-resident f_prev/f_next into nodes!
    let nn = nodes.len();
    for id in 0..nn {
        nodes[id].set_prev0(f_prev[id]);
        nodes[id].set_next0(f_next[id]);
    }

    // Close Side-1 circular list: l_a then l_b
    let mut prev1 = 0u32;
    for &(head, tail) in &[l_a, l_b] {
        if tail == 0 {
            continue;
        }
        nodes[prev1 as usize].set_next1(head);
        nodes[head as usize].set_prev1(prev1);
        prev1 = tail;
    }
    nodes[prev1 as usize].set_next1(0);
    nodes[0].set_prev1(prev1);

    let initial_nodes = (nn - 1) as u64;
    rules.clear();

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let remaining = n - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_loop::<N, true>(nodes, rules, remaining)
    } else {
        eliminate_loop::<N, false>(nodes, rules, remaining)
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = rules.len() as u64;

    // Assign compact [0, m) image coordinates on Side 1
    assign_bottom(nodes, geom.m as u32);

    // Prepare materialisation buffers
    rep.n = n as usize;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    memo.clear();
    memo.resize(rules.len(), u32::MAX);

    if pairs.len() < 2 * PAIR_SLOTS {
        pairs.resize(2 * PAIR_SLOTS, 0);
    } else {
        pairs[..2 * PAIR_SLOTS].fill(0);
    }
    if contents.len() < CONTENT_SLOTS {
        contents.resize(CONTENT_SLOTS, 0);
    } else {
        contents[..CONTENT_SLOTS].fill(0);
    }

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving_nodes += 1;
        let w = nodes[id as usize].width() as usize;
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        let code = intern_v4b(
            handle,
            rules,
            memo,
            &mut pairs[..2 * PAIR_SLOTS],
            &mut contents[..CONTENT_SLOTS],
            stack,
            tmp_word,
            rel_memos,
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
            for j in 0..w {
                rep.edges[k + j] = shifted | (dst + j as u32);
            }
        } else {
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
        k += w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    *prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let peak_scratch_cap_bytes = nodes.capacity() * std::mem::size_of::<N>()
        + f_prev.capacity() * 4
        + f_next.capacity() * 4
        + rules.capacity() * 16
        + memo.capacity() * 4
        + stack.capacity() * 8
        + tmp_word.capacity()
        + rel_memos.capacity() * 8
        + pairs.capacity() * 4
        + contents.capacity() * 4;

    V4bDetail {
        initial_nodes,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes,
    }
}

/// `v4b_endpoint_compact`: Branch-and-bound O(r) discovery + zero-scatter O(r) exchange +
/// 7-byte inline `u64` handles + certified spiral specialisation + zero-dead-byte materialisation.
pub fn construct_v4b_endpoint_compact(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 10;
    let v4b = &mut scratch.v4b;
    let (detail, node_bytes) = if max_nodes <= NARROW_NODES {
        let d = run_v4b_with::<NarrowNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.narrow_nodes,
            &mut v4b.f_prev_u32,
            &mut v4b.f_next_u32,
            &mut v4b.rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (
            d,
            v4b.narrow_nodes.len() * std::mem::size_of::<NarrowNode>(),
        )
    } else {
        let d = run_v4b_with::<WideNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.wide_nodes,
            &mut v4b.f_prev_u32,
            &mut v4b.f_next_u32,
            &mut v4b.rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (d, v4b.wide_nodes.len() * std::mem::size_of::<WideNode>())
    };
    v4b.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    // Length-based peak scratch comparable to v2:
    let tg_bytes: usize = v4b.two_grams_packed.iter().map(|v| v.len() * 4).sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let p23_bytes = node_bytes
        + v4b.rules.len() * 16
        + v4b.memo.len() * 4
        + v4b.f_prev_u32.len() * 4
        + v4b.f_next_u32.len() * 4
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = p1_bytes.max(p23_bytes);

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: detail.steps,
        multi_nodes: detail.rules,
        pieces: detail.surviving_nodes,
        levels: detail.spirals,
    })
}

// ---------------------------------------------------------------------------
// `v4d_endpoint_direct7`: 7-byte inline u64 handles + single-pass direct tbl
// (per-bucket `next_t_cut` + zero staging buffers + sequential Side-1 splices)
// + split `short_rules`/`long_rules` arenas (compact memo only for len >= 16).
// ---------------------------------------------------------------------------

#[inline(always)]
fn join7_split(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if ((left | right) & TAG_RULE) == 0 {
        let ll = (left >> 56) as u32;
        let rl = (right >> 56) as u32;
        let len = ll + rl;
        if len <= 7 {
            let lp = left & INLINE_PAYLOAD_MASK;
            let rp = right & INLINE_PAYLOAD_MASK;
            return (u64::from(len) << 56) | lp | (rp << (8 * ll));
        }
        let lp = u128::from(left & INLINE_PAYLOAD_MASK);
        let rp = u128::from(right & INLINE_PAYLOAD_MASK);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG_RULE | (u64::from(len) << LEN_SHIFT) | id;
    }
    join7_split_slow(short_rules, long_rules, left, right)
}

#[inline(never)]
fn join7_split_slow(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if left == 0 {
        return right;
    }
    if right == 0 {
        return left;
    }
    let ll = handle_len(left);
    let rl = handle_len(right);
    let len = ll + rl;
    if len <= 15 {
        let lp = inline_u128(short_rules, left);
        let rp = inline_u128(short_rules, right);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        TAG_RULE | (u64::from(len) << LEN_SHIFT) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG_RULE | (u64::from(len) << LEN_SHIFT) | id
    }
}

fn power7_split(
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
                join7_split(short_rules, long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join7_split(short_rules, long_rules, base, base);
    }
}

fn eliminate_v4d<N: NodeLinks, const SPIRALS: bool>(
    nodes: &mut [N],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    let mut steps = 0u64;
    let mut spirals = 0u64;
    while left > 0 {
        let x = nodes[0].prev0();
        let y = nodes[0].prev1();
        let aw = nodes[x as usize].width();
        let bw = nodes[y as usize].width();
        if SPIRALS && x != y {
            if aw > bw && nodes[y as usize].prev1() == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power7_split(short_rules, long_rules, nodes[x as usize].word(), q);
                let w_new = join7_split(short_rules, long_rules, nodes[y as usize].word(), tail);
                nodes[y as usize].set_word(w_new);
                nodes[x as usize].set_width(aw - q * bw);
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && nodes[x as usize].prev0() == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power7_split(short_rules, long_rules, nodes[y as usize].word(), q);
                let w_new = join7_split(short_rules, long_rules, head, nodes[x as usize].word());
                nodes[x as usize].set_word(w_new);
                nodes[y as usize].set_width(bw - q * aw);
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }
        let w = aw.min(bw);
        left -= w;
        steps += 1;
        if x == y {
            pop_tail0(nodes, x);
            pop_tail1(nodes, x);
            continue;
        }
        let word = join7_split(
            short_rules,
            long_rules,
            nodes[y as usize].word(),
            nodes[x as usize].word(),
        );
        if aw <= bw {
            pop_tail0(nodes, x);
            insert_after0(nodes, y, x);
            nodes[x as usize].set_word(word);
            if aw == bw {
                cut0(nodes, y);
                pop_tail1(nodes, y);
            } else {
                nodes[y as usize].set_width(bw - w);
            }
        } else {
            pop_tail1(nodes, y);
            insert_after1(nodes, x, y);
            nodes[y as usize].set_word(word);
            nodes[x as usize].set_width(aw - w);
        }
    }
    (steps, spirals)
}

#[allow(clippy::too_many_arguments)]
fn expand7_split_to_tmp(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    spelling: &[u8],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    tmp_word.clear();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            tmp_word.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK) as usize;
            let len = ((h >> LEN_SHIFT) & LEN_MASK) as usize;
            if len <= 15 {
                let r = short_rules[id];
                let mut buf = [0u8; 16];
                buf[0..8].copy_from_slice(&r[0].to_le_bytes());
                buf[8..16].copy_from_slice(&r[1].to_le_bytes());
                tmp_word.extend_from_slice(&buf[..len]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    tmp_word.extend_from_slice(&spelling[s..s + len]);
                } else {
                    rel_memos.push((id as u32, tmp_word.len() as u32));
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
fn intern_v4d(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &mut [u32],
    pairs: &mut [u32],
    contents: &mut [u32],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    if (handle & TAG_RULE) == 0 {
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let bytes = &buf[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            if ol == len && &rep.spelling[os..os + ol] == bytes {
                return prev - 1;
            }
        }
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(bytes);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        contents[cslot] = c + 1;
        return c;
    }

    let id = (handle & ID_MASK) as u32;
    let len = ((handle >> LEN_SHIFT) & LEN_MASK) as usize;
    let pkey = if len <= 15 {
        id + 1
    } else {
        0x8000_0000 | (id + 1)
    };
    let pslot = 2 * ((pkey.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == pkey {
        return pairs[pslot + 1];
    }

    let code = if len <= 15 {
        let r = short_rules[id as usize];
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&r[0].to_le_bytes());
        buf[8..16].copy_from_slice(&r[1].to_le_bytes());
        let bytes = &buf[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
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
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(start));
            contents[cslot] = c + 1;
            c
        }
    } else {
        let m = memo[id as usize];
        if m != u32::MAX {
            let start = m as usize;
            let bytes = &rep.spelling[start..start + len];
            let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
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
            expand7_split_to_tmp(
                handle,
                short_rules,
                long_rules,
                memo,
                &rep.spelling,
                stack,
                tmp_word,
                rel_memos,
            );
            let bytes = tmp_word.as_slice();
            let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
            let prev = contents[cslot];
            let mut hit_start: Option<(u32, u32)> = None;
            if prev != 0 {
                let old = (prev - 1) as usize;
                let sp = rep.spans[old];
                let ol = (sp >> 32) as usize;
                let os = sp as u32;
                if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                    hit_start = Some((prev - 1, os));
                }
            }
            let (c, base_start) = if let Some((old_code, old_start)) = hit_start {
                (old_code, old_start)
            } else {
                let start = rep.spelling.len() as u32;
                rep.spelling.extend_from_slice(bytes);
                let c = rep.spans.len() as u32;
                rep.spans.push(((len as u64) << 32) | u64::from(start));
                contents[cslot] = c + 1;
                (c, start)
            };
            for &(sub_id, rel_off) in rel_memos.iter() {
                memo[sub_id as usize] = base_start + rel_off;
            }
            c
        }
    };

    pairs[pslot] = pkey;
    pairs[pslot + 1] = code;
    code
}

#[allow(clippy::too_many_arguments)]
fn run_v4d_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    nodes: &mut Vec<N>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    rep: &mut FlatSpanMap,
    table_ns: &mut u64,
    prop_ns: &mut u64,
) -> V4bDetail {
    let t_tbl0 = Instant::now();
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

    // Exact per-bucket next F-cut: slow path runs <= 8 times per block instead of millions!
    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    let max_nodes = r + 2 * ncuts + 2;
    nodes.clear();
    nodes.reserve(max_nodes);
    nodes.push(N::default()); // sentinel 0

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    let mut a_ranges = [(0u32, 0u32); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u32, 0u32); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut widest = 0u32;

    let mut emit_direct =
        |nodes: &mut Vec<N>, w: u32, lit: u64, ci: usize, in_a_f: bool, in_a_l: bool| {
            let id = nodes.len() as u32;
            if w > widest {
                widest = w;
            }
            let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
            let prev0 = list0.1;
            let mut node = N::default();
            node.set_prev0(prev0);
            node.set_prev1(id - 1);
            node.set_next1(id + 1);
            node.set_width(w);
            node.set_word(lit);
            nodes.push(node);
            if prev0 == 0 {
                list0.0 = id;
            } else {
                nodes[prev0 as usize].set_next0(id);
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
        let lit = literal(c);

        while next_u_cut <= u {
            cut_idx += 1;
            next_u_cut = cuts[cut_idx];
        }

        // Fast path: 99.99% of runs (including the largest F-bucket!)
        if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
            emit_direct(nodes, w, lit, ci, geom.is_anchor(t), geom.is_anchor(u));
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
                emit_direct(nodes, w, lit, ci, geom.is_anchor(t), geom.is_anchor(u));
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
                    emit_direct(nodes, sw, lit, ci, geom.is_anchor(st), geom.is_anchor(su));
                    prev_o = o;
                }
            }
            if t_end > next_t_cut[ci] {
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

    // Close Side 0 circular list: f_a[0..256] then f_b[0..256]
    let mut prev0 = 0u32;
    for &(head, tail) in &f_a {
        if tail == 0 {
            continue;
        }
        nodes[prev0 as usize].set_next0(head);
        nodes[head as usize].set_prev0(prev0);
        prev0 = tail;
    }
    for &(head, tail) in &f_b {
        if tail == 0 {
            continue;
        }
        nodes[prev0 as usize].set_next0(head);
        nodes[head as usize].set_prev0(prev0);
        prev0 = tail;
    }
    nodes[prev0 as usize].set_next0(0);
    nodes[0].set_prev0(prev0);

    // Close Side 1 circular list by splicing <= 5 contiguous ranges in O(1)!
    let mut prev1 = 0u32;
    for &(lo, hi) in a_ranges[..na_ranges]
        .iter()
        .chain(b_ranges[..nb_ranges].iter())
    {
        nodes[prev1 as usize].set_next1(lo);
        nodes[lo as usize].set_prev1(prev1);
        prev1 = hi;
    }
    nodes[prev1 as usize].set_next1(0);
    nodes[0].set_prev1(prev1);

    let initial_nodes = (nodes.len() - 1) as u64;
    short_rules.clear();
    long_rules.clear();

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let remaining = n - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_v4d::<N, true>(nodes, short_rules, long_rules, remaining)
    } else {
        eliminate_v4d::<N, false>(nodes, short_rules, long_rules, remaining)
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = (short_rules.len() + long_rules.len()) as u64;

    assign_bottom(nodes, geom.m as u32);

    rep.n = n as usize;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    memo.clear();
    memo.resize(long_rules.len(), u32::MAX);

    if pairs.len() < 2 * PAIR_SLOTS {
        pairs.resize(2 * PAIR_SLOTS, 0);
    } else {
        pairs[..2 * PAIR_SLOTS].fill(0);
    }
    if contents.len() < CONTENT_SLOTS {
        contents.resize(CONTENT_SLOTS, 0);
    } else {
        contents[..CONTENT_SLOTS].fill(0);
    }

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving_nodes += 1;
        let w = nodes[id as usize].width() as usize;
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        let code = intern_v4d(
            handle,
            short_rules,
            long_rules,
            memo,
            &mut pairs[..2 * PAIR_SLOTS],
            &mut contents[..CONTENT_SLOTS],
            stack,
            tmp_word,
            rel_memos,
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
            for j in 0..w {
                rep.edges[k + j] = shifted | (dst + j as u32);
            }
        } else {
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
        k += w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    *prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let peak_scratch_cap_bytes = nodes.capacity() * std::mem::size_of::<N>()
        + (short_rules.capacity() + long_rules.capacity()) * 16
        + memo.capacity() * 4
        + stack.capacity() * 8
        + tmp_word.capacity()
        + rel_memos.capacity() * 8
        + pairs.capacity() * 4
        + contents.capacity() * 4;

    V4bDetail {
        initial_nodes,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_v4e_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    nodes: &mut Vec<N>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    rep: &mut FlatSpanMap,
    rle: &mut RleU8Map,
    mv: &mut MoveOnlineScratch,
    sink: V4eSink,
    pieces: &mut Vec<Piece>,
    mut census: Option<&mut Vec<[u32; 4]>>,
    table_ns: &mut u64,
    prop_ns: &mut u64,
) -> V4bDetail {
    let t_tbl0 = Instant::now();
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

    // Exact per-bucket next F-cut: slow path runs <= 8 times per block instead of millions!
    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    let max_nodes = r + 2 * ncuts + 2;
    nodes.clear();
    nodes.reserve(max_nodes);
    nodes.push(N::default()); // sentinel 0

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    let mut a_ranges = [(0u32, 0u32); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u32, 0u32); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut widest = 0u32;

    let mut emit_direct =
        |nodes: &mut Vec<N>, w: u32, lit: u64, ci: usize, in_a_f: bool, in_a_l: bool| {
            let id = nodes.len() as u32;
            if w > widest {
                widest = w;
            }
            let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
            let prev0 = list0.1;
            let mut node = N::default();
            node.set_prev0(prev0);
            node.set_prev1(id - 1);
            node.set_next1(id + 1);
            node.set_width(w);
            node.set_word(lit);
            nodes.push(node);
            if prev0 == 0 {
                list0.0 = id;
            } else {
                nodes[prev0 as usize].set_next0(id);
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
        let lit = literal(c);

        while next_u_cut <= u {
            cut_idx += 1;
            next_u_cut = cuts[cut_idx];
        }

        // Fast path: 99.99% of runs (including the largest F-bucket!)
        if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
            emit_direct(nodes, w, lit, ci, geom.is_anchor(t), geom.is_anchor(u));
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
                emit_direct(nodes, w, lit, ci, geom.is_anchor(t), geom.is_anchor(u));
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
                    emit_direct(nodes, sw, lit, ci, geom.is_anchor(st), geom.is_anchor(su));
                    prev_o = o;
                }
            }
            if t_end > next_t_cut[ci] {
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

    // Close Side 0 circular list: f_a[0..256] then f_b[0..256]
    let mut prev0 = 0u32;
    for &(head, tail) in &f_a {
        if tail == 0 {
            continue;
        }
        nodes[prev0 as usize].set_next0(head);
        nodes[head as usize].set_prev0(prev0);
        prev0 = tail;
    }
    for &(head, tail) in &f_b {
        if tail == 0 {
            continue;
        }
        nodes[prev0 as usize].set_next0(head);
        nodes[head as usize].set_prev0(prev0);
        prev0 = tail;
    }
    nodes[prev0 as usize].set_next0(0);
    nodes[0].set_prev0(prev0);

    // Close Side 1 circular list by splicing <= 5 contiguous ranges in O(1)!
    let mut prev1 = 0u32;
    for &(lo, hi) in a_ranges[..na_ranges]
        .iter()
        .chain(b_ranges[..nb_ranges].iter())
    {
        nodes[prev1 as usize].set_next1(lo);
        nodes[lo as usize].set_prev1(prev1);
        prev1 = hi;
    }
    nodes[prev1 as usize].set_next1(0);
    nodes[0].set_prev1(prev1);

    let initial_nodes = (nodes.len() - 1) as u64;
    short_rules.clear();
    long_rules.clear();

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let remaining = n - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_v4d::<N, true>(nodes, short_rules, long_rules, remaining)
    } else {
        eliminate_v4d::<N, false>(nodes, short_rules, long_rules, remaining)
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = (short_rules.len() + long_rules.len()) as u64;

    assign_bottom(nodes, geom.m as u32);

    rep.n = n as usize;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.clear();
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    memo.clear();
    memo.resize(long_rules.len(), u32::MAX);

    if pairs.len() < 2 * PAIR_SLOTS {
        pairs.resize(2 * PAIR_SLOTS, 0);
    } else {
        pairs[..2 * PAIR_SLOTS].fill(0);
    }
    if contents.len() < CONTENT_SLOTS {
        contents.resize(CONTENT_SLOTS, 0);
    } else {
        contents[..CONTENT_SLOTS].fill(0);
    }

    // Pass over the surviving Side-0 bands: intern each band's word (the dictionary is built here,
    // inside the paid comparison) and write one derived-column piece per band in I coordinates.
    // The `orig_ptr` anchor (`mark`) and the anchor whose excursion is split at `orig_ptr`
    // (`r_split`) are taken out into the primary-row rule; `r_split` becomes a wildcard piece.
    let mark = geom.mark;
    let outside = geom.orig_outside;
    let shift = u32::from(outside && geom.orig_ptr < geom.l3);
    let kk = geom.r3 - geom.l3;
    let mut s2: Option<(u32, u32)> = None; // (dst_A, code) of the mark anchor
    let mut s1: Option<(u32, u32)> = None; // (r_split in I coords, code)
    pieces.clear();
    let mut surviving_nodes = 0u64;
    let mut k = 0u32;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving_nodes += 1;
        let w = nodes[id as usize].width();
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        let code = intern_v4d(
            handle,
            short_rules,
            long_rules,
            memo,
            &mut pairs[..2 * PAIR_SLOTS],
            &mut contents[..CONTENT_SLOTS],
            stack,
            tmp_word,
            rel_memos,
            rep,
        );
        if let Some(c) = census.as_deref_mut() {
            c.push([k, w, dst, code]);
        }
        if !outside || (k + w <= mark || k > mark) && !(dst <= mark && mark < dst + w) {
            // Fast path: an ordinary band, wholly inside I and not entering `orig_ptr`.
            let start = k - if k > mark { shift } else { 0 };
            let delta = (dst - shift).wrapping_sub(start) as u16;
            push_piece(pieces, start, w, code, delta);
        } else {
            for j in 0..w {
                let a = k + j;
                let d = dst + j;
                if a == mark {
                    s2 = Some((d, code));
                    continue;
                }
                let r = a - if a > mark { shift } else { 0 };
                if d == mark {
                    s1 = Some((r, code));
                    pieces.push(Piece {
                        start: r,
                        width: 1,
                        code: WILD,
                        delta: 0,
                    });
                    continue;
                }
                let delta = (d - shift).wrapping_sub(r) as u16;
                push_piece(pieces, r, 1, code, delta);
            }
        }
        k += w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(k as usize, geom.m);
    let rule = if !outside {
        PrimaryRule::Inside { mark_r: mark }
    } else {
        let (d2, c2) = s2.expect("mark anchor");
        if d2 == mark {
            PrimaryRule::OutsideDisjoint {
                self_span: rep.spans[c2 as usize],
            }
        } else {
            let (r_split, c1) = s1.expect("r_split anchor");
            PrimaryRule::OutsideMeeting {
                r_split,
                r_dest: d2 - shift,
                s1_span: rep.spans[c1 as usize],
                s2_span: rep.spans[c2 as usize],
            }
        }
    };
    match sink {
        V4eSink::RleU8 => {
            assert!(
                write_rle(rle, pieces, kk, rule, rep),
                "v4e: k or code exceeds 16 bits"
            );
            rle.n = n as usize;
        }
        V4eSink::MoveD1Btree => {
            assert!(
                write_move_d1_btree(mv, pieces, kk, rule, rep),
                "v4e_move_d1_btree: failed"
            );
            mv.n = n as usize;
        }
        V4eSink::MoveD1Bitset => {
            assert!(
                write_move_d1_bitset(mv, pieces, kk, rule, rep),
                "v4e_move_d1_bitset: failed"
            );
            mv.n = n as usize;
        }
        V4eSink::MoveFf1Bitset => {
            assert!(
                write_move_ff1_bitset(mv, pieces, kk, rule, rep),
                "v4e_move_ff1_bitset: failed"
            );
            mv.n = n as usize;
        }
    }

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    *prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let peak_scratch_cap_bytes = nodes.capacity() * std::mem::size_of::<N>()
        + (short_rules.capacity() + long_rules.capacity()) * 16
        + memo.capacity() * 4
        + stack.capacity() * 8
        + tmp_word.capacity()
        + rel_memos.capacity() * 8
        + pairs.capacity() * 4
        + contents.capacity() * 4;

    V4bDetail {
        initial_nodes,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes,
    }
}

/// `v4d_endpoint_direct7`: Branch-and-bound O(r) discovery + single-pass direct `tbl`
/// (`next_t_cut`, zero staging buffers, sequential Side-1 range splices) + 7-byte inline `u64`
/// handles + split `short_rules`/`long_rules` + zero-dead-byte materialisation.
pub fn construct_v4d_endpoint_direct7(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 10;
    let v4b = &mut scratch.v4b;
    let v4c = &mut scratch.v4c;
    let (detail, node_bytes) = if max_nodes <= NARROW_NODES {
        let d = run_v4d_with::<NarrowNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.narrow_nodes,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (
            d,
            v4b.narrow_nodes.len() * std::mem::size_of::<NarrowNode>(),
        )
    } else {
        let d = run_v4d_with::<WideNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.wide_nodes,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (d, v4b.wide_nodes.len() * std::mem::size_of::<WideNode>())
    };
    v4b.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let tg_bytes: usize = v4b.two_grams_packed.iter().map(|v| v.len() * 4).sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let p23_bytes = node_bytes
        + (v4c.short_rules.len() + v4c.long_rules.len()) * 16
        + v4b.memo.len() * 4
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = p1_bytes.max(p23_bytes);

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: detail.steps,
        multi_nodes: detail.rules,
        pieces: detail.surviving_nodes,
        levels: detail.spirals,
    })
}

/// `v4e_bands_rle_u8`: `v4d`'s discovery, table and elimination, then `derived_select_rle_u8`
/// written directly from the surviving bands (no per-anchor edges). `census`, when given,
/// receives every surviving band `(start, width, dst, code)` in A coordinates.
#[allow(clippy::too_many_arguments)]
pub fn construct_v4e_bands_rle_u8(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
    census: Option<&mut Vec<[u32; 4]>>,
) -> Result<ConstructStats, &'static str> {
    construct_v4e_with_sink(
        records,
        n,
        orig_ptr,
        enforce_guard,
        scratch,
        rep,
        census,
        V4eSink::RleU8,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn construct_v4e_with_sink(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
    census: Option<&mut Vec<[u32; 4]>>,
    sink: V4eSink,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut rle_own = std::mem::take(&mut scratch.rle);
    rle_own.clear();
    let rle = &mut rle_own;
    let mut mv_own = std::mem::take(&mut scratch.mv);
    mv_own.clear();
    let mv = &mut mv_own;
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        scratch.rle = rle_own;
        scratch.mv = mv_own;
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        scratch.rle = rle_own;
        scratch.mv = mv_own;
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 10;
    let v4b = &mut scratch.v4b;
    let v4c = &mut scratch.v4c;
    let pieces = &mut v4b.pieces;
    let mut census = census;
    let (detail, node_bytes) = if max_nodes <= NARROW_NODES {
        let d = run_v4e_with::<NarrowNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.narrow_nodes,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            rle,
            mv,
            sink,
            pieces,
            census.as_deref_mut(),
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (
            d,
            v4b.narrow_nodes.len() * std::mem::size_of::<NarrowNode>(),
        )
    } else {
        let d = run_v4e_with::<WideNode>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4b.wide_nodes,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4b.memo,
            &mut v4b.stack,
            &mut v4b.tmp_word,
            &mut v4b.rel_memos,
            &mut v4b.pairs,
            &mut v4b.contents,
            rep,
            rle,
            mv,
            sink,
            pieces,
            census,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (d, v4b.wide_nodes.len() * std::mem::size_of::<WideNode>())
    };
    v4b.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let tg_bytes: usize = v4b.two_grams_packed.iter().map(|v| v.len() * 4).sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let move_extra = if sink == V4eSink::RleU8 {
        0
    } else {
        mv.scratch_cap_bytes()
    };
    let p23_bytes = node_bytes
        + (v4c.short_rules.len() + v4c.long_rules.len()) * 16
        + v4b.memo.len() * 4
        + v4b.pieces.len() * std::mem::size_of::<Piece>()
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4
        + move_extra;
    let peak_scratch_bytes = p1_bytes.max(p23_bytes);

    scratch.rle = rle_own;
    scratch.mv = mv_own;
    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: detail.steps,
        multi_nodes: detail.rules,
        pieces: detail.surviving_nodes,
        levels: detail.spirals,
    })
}

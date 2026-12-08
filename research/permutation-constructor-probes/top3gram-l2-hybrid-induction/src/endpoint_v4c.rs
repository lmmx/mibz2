#![allow(dead_code, clippy::all)]
//! `v4c_endpoint_staged`: Decoupled L2-hot Side-0 staging + 16-byte `NarrowNode16` (24-byte `WideNode24`)
//! with 44-bit 5-byte inline word handles + split `short_rules`/`long_rules` arenas
//! for `top_3gram_flat_c32_1lane` (protocol-v4-induction.md Section 5).
//!
//! Standalone `#![forbid(unsafe_code)]` module under `research/permutation-constructor-probes/top3gram-flat-c32/`.

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, FlatSpanMap, PhaseTimings,
    INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use std::time::Instant;

const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

// 44-bit word handle (stored in high 44 bits of `ww: u64`, or standalone in low 44 bits):
//   bit 43 == 0: inline word of length 0..=5 bytes:
//                bits 40..43 = len (0..=5), bits 0..40 = 5 little-endian payload bytes.
//   bit 43 == 1: arena rule (len >= 6):
//                bits 0..23  = rule_id (up to 8,388,608 rules in either short_rules or long_rules),
//                bits 23..43 = exact byte length (20 bits, up to 1,048,575; never saturates).
//                If len <= 15 -> `short_rules[id]` (15-byte inline u128, zero memo).
//                If len >= 16 -> `long_rules[id]` ([left_h44, right_h44], memo[id]).
const WIDTH_MASK: u64 = (1u64 << 20) - 1;
const WORD_SHIFT: u32 = 20;
const TAG44_RULE: u64 = 1u64 << 43;
const ID44_MASK: u64 = (1u64 << 23) - 1;
const LEN44_SHIFT: u32 = 23;
const LEN44_MASK: u64 = (1u64 << 20) - 1;
const INLINE44_PAYLOAD_MASK: u64 = (1u64 << 40) - 1;

const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn literal44(byte: u8) -> u64 {
    (1u64 << 40) | u64::from(byte)
}

#[inline(always)]
fn handle44_len(h: u64) -> u32 {
    if (h & TAG44_RULE) == 0 {
        (h >> 40) as u32
    } else {
        ((h >> LEN44_SHIFT) & LEN44_MASK) as u32
    }
}

trait LinkIdx: Copy + Default {
    fn from_u32(v: u32) -> Self;
    fn to_u32(self) -> u32;
}

impl LinkIdx for u16 {
    #[inline(always)]
    fn from_u32(v: u32) -> Self {
        v as u16
    }
    #[inline(always)]
    fn to_u32(self) -> u32 {
        u32::from(self)
    }
}

impl LinkIdx for u32 {
    #[inline(always)]
    fn from_u32(v: u32) -> Self {
        v
    }
    #[inline(always)]
    fn to_u32(self) -> u32 {
        self
    }
}

trait PackedNode: Copy + Default {
    type Idx: LinkIdx;
    fn from_staged(p0: u32, n0: u32, p1: u32, n1: u32, width: u32, word: u64) -> Self;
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

/// 16-byte packed node (4 nodes per 64-byte cache line, zero padding).
#[derive(Clone, Copy, Default)]
pub struct NarrowNode16 {
    links0: u32,
    links1: u32,
    ww: u64,
}

const _: () = assert!(std::mem::size_of::<NarrowNode16>() == 16);

impl PackedNode for NarrowNode16 {
    type Idx = u16;
    #[inline(always)]
    fn from_staged(p0: u32, n0: u32, p1: u32, n1: u32, width: u32, word: u64) -> Self {
        Self {
            links0: p0 | (n0 << 16),
            links1: p1 | (n1 << 16),
            ww: u64::from(width) | (word << WORD_SHIFT),
        }
    }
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
        (self.ww & WIDTH_MASK) as u32
    }
    #[inline(always)]
    fn set_width(&mut self, w: u32) {
        self.ww = (self.ww & !WIDTH_MASK) | u64::from(w);
    }
    #[inline(always)]
    fn word(&self) -> u64 {
        self.ww >> WORD_SHIFT
    }
    #[inline(always)]
    fn set_word(&mut self, w: u64) {
        self.ww = (self.ww & WIDTH_MASK) | (w << WORD_SHIFT);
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

/// 24-byte packed wide node (25% smaller than v4b's 32-byte WideNode).
#[derive(Clone, Copy, Default)]
pub struct WideNode24 {
    prev0: u32,
    next0: u32,
    prev1: u32,
    next1: u32,
    ww: u64,
}

const _: () = assert!(std::mem::size_of::<WideNode24>() == 24);

impl PackedNode for WideNode24 {
    type Idx = u32;
    #[inline(always)]
    fn from_staged(p0: u32, n0: u32, p1: u32, n1: u32, width: u32, word: u64) -> Self {
        Self {
            prev0: p0,
            next0: n0,
            prev1: p1,
            next1: n1,
            ww: u64::from(width) | (word << WORD_SHIFT),
        }
    }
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
        (self.ww & WIDTH_MASK) as u32
    }
    #[inline(always)]
    fn set_width(&mut self, w: u32) {
        self.ww = (self.ww & !WIDTH_MASK) | u64::from(w);
    }
    #[inline(always)]
    fn word(&self) -> u64 {
        self.ww >> WORD_SHIFT
    }
    #[inline(always)]
    fn set_word(&mut self, w: u64) {
        self.ww = (self.ww & WIDTH_MASK) | (w << WORD_SHIFT);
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

#[allow(dead_code)]
#[derive(Default, Clone, Copy)]
pub struct V4cDetail {
    pub initial_nodes: u64,
    pub steps: u64,
    pub spirals: u64,
    pub short_rules: u64,
    pub long_rules: u64,
    pub surviving_nodes: u64,
    pub elim_ns: u64,
    pub mat_ns: u64,
    pub peak_scratch_cap_bytes: usize,
}

#[derive(Default)]
pub struct V4cScratch {
    // Decoupled L2-hot staging arrays
    pub stage_prev_u16: Vec<u16>,
    pub stage_next_u16: Vec<u16>,
    pub stage_prev_u32: Vec<u32>,
    pub stage_next_u32: Vec<u32>,
    pub piece_wc: Vec<u32>,
    // Packed node arrays
    pub narrow_nodes: Vec<NarrowNode16>,
    pub wide_nodes: Vec<WideNode24>,
    // Split rule arenas: short (6..=15 B, zero memo) and long (>= 16 B, compact memo)
    pub short_rules: Vec<[u64; 2]>,
    pub long_rules: Vec<[u64; 2]>,
    // Materialisation scratch
    pub memo: Vec<u32>,
    pub stack: Vec<u64>,
    pub tmp_word: Vec<u8>,
    pub rel_memos: Vec<(u32, u32)>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    pub last_detail: V4cDetail,
}

// ---------------------------------------------------------------------------
// 44-bit Rule Join & Elimination Engine
// ---------------------------------------------------------------------------

#[inline(always)]
fn join44(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if ((left | right) & TAG44_RULE) == 0 {
        let ll = (left >> 40) as u32;
        let rl = (right >> 40) as u32;
        let len = ll + rl;
        if len <= 5 {
            let lp = left & INLINE44_PAYLOAD_MASK;
            let rp = right & INLINE44_PAYLOAD_MASK;
            return (u64::from(len) << 40) | lp | (rp << (8 * ll));
        }
        // 6 <= len <= 10: inline u128 in short_rules (zero memo)
        let lp = u128::from(left & INLINE44_PAYLOAD_MASK);
        let rp = u128::from(right & INLINE44_PAYLOAD_MASK);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG44_RULE | (u64::from(len) << LEN44_SHIFT) | id;
    }
    join44_slow(short_rules, long_rules, left, right)
}

#[inline(never)]
fn join44_slow(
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
    let ll = handle44_len(left);
    let rl = handle44_len(right);
    let len = ll + rl;
    if len <= 15 {
        let lp = inline44_u128(short_rules, left);
        let rp = inline44_u128(short_rules, right);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        TAG44_RULE | (u64::from(len) << LEN44_SHIFT) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG44_RULE | (u64::from(len) << LEN44_SHIFT) | id
    }
}

#[inline(always)]
fn inline44_u128(short_rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG44_RULE) == 0 {
        u128::from(h & INLINE44_PAYLOAD_MASK)
    } else {
        let r = short_rules[(h & ID44_MASK) as usize];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

fn power44(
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
                join44(short_rules, long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join44(short_rules, long_rules, base, base);
    }
}

#[inline(always)]
fn cut0<N: PackedNode>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev0();
    let n = nodes[id as usize].next0();
    nodes[p as usize].set_next0(n);
    nodes[n as usize].set_prev0(p);
}

#[inline(always)]
fn pop_tail0<N: PackedNode>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev0();
    nodes[p as usize].set_next0(0);
    nodes[0].set_prev0(p);
}

#[inline(always)]
fn pop_tail1<N: PackedNode>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev1();
    nodes[p as usize].set_next1(0);
    nodes[0].set_prev1(p);
}

#[inline(always)]
fn insert_after0<N: PackedNode>(nodes: &mut [N], at: u32, id: u32) {
    let n = nodes[at as usize].next0();
    nodes[id as usize].set_prev0(at);
    nodes[id as usize].set_next0(n);
    nodes[at as usize].set_next0(id);
    nodes[n as usize].set_prev0(id);
}

#[inline(always)]
fn insert_after1<N: PackedNode>(nodes: &mut [N], at: u32, id: u32) {
    let n = nodes[at as usize].next1();
    nodes[id as usize].set_prev1(at);
    nodes[id as usize].set_next1(n);
    nodes[at as usize].set_next1(id);
    nodes[n as usize].set_prev1(id);
}

fn eliminate_v4c<N: PackedNode, const SPIRALS: bool>(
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
                let tail = power44(short_rules, long_rules, nodes[x as usize].word(), q);
                let w_new = join44(short_rules, long_rules, nodes[y as usize].word(), tail);
                nodes[y as usize].set_word(w_new);
                nodes[x as usize].set_width(aw - q * bw);
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && nodes[x as usize].prev0() == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power44(short_rules, long_rules, nodes[y as usize].word(), q);
                let w_new = join44(short_rules, long_rules, head, nodes[x as usize].word());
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
        let word = join44(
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

fn assign_bottom<N: PackedNode>(nodes: &mut [N], rows: u32) {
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

#[allow(clippy::too_many_arguments)]
fn expand44_to_tmp(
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
        if (h & TAG44_RULE) == 0 {
            let len = (h >> 40) as usize;
            let buf = h.to_le_bytes();
            tmp_word.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID44_MASK) as usize;
            let len = ((h >> LEN44_SHIFT) & LEN44_MASK) as usize;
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
fn intern_v4c(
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
    if (handle & TAG44_RULE) == 0 {
        let len = (handle >> 40) as usize;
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

    let id = (handle & ID44_MASK) as u32;
    let len = ((handle >> LEN44_SHIFT) & LEN44_MASK) as usize;
    // Key pairs by (is_long << 31) | (id + 1) so short_rules and long_rules ids never collide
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
            expand44_to_tmp(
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
fn run_v4c_with<N: PackedNode>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    nodes: &mut Vec<N>,
    stage_prev: &mut Vec<N::Idx>,
    stage_next: &mut Vec<N::Idx>,
    piece_wc: &mut Vec<u32>,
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
) -> V4cDetail {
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

    let mut cut_bucket = [0u8; 256];
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        cut_bucket[c] = 1;
    }

    let max_nodes = r + 2 * ncuts + 2;
    stage_prev.clear();
    stage_prev.reserve(max_nodes);
    stage_prev.push(N::Idx::from_u32(0));
    stage_next.clear();
    stage_next.reserve(max_nodes);
    stage_next.push(N::Idx::from_u32(0));
    piece_wc.clear();
    piece_wc.reserve(max_nodes);
    piece_wc.push(0);

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    // Side-1 contiguous node-id ranges (at most 2 anchor ranges + 3 complement ranges)
    let mut a_ranges = [(0u32, 0u32); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u32, 0u32); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut widest = 0u32;

    // Pass A (L2-hot): stage Side-0 links into compact u16/u32 arrays without touching `nodes`!
    let mut emit_staged = |stage_prev: &mut Vec<N::Idx>,
                           stage_next: &mut Vec<N::Idx>,
                           piece_wc: &mut Vec<u32>,
                           w: u32,
                           c: u8,
                           in_a_f: bool,
                           in_a_l: bool| {
        let id = piece_wc.len() as u32;
        if w > widest {
            widest = w;
        }
        piece_wc.push((w << 8) | u32::from(c));
        let ci = usize::from(c);
        let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
        let prev0 = list0.1;
        if prev0 == 0 {
            list0.0 = id;
        } else {
            stage_next[prev0 as usize] = N::Idx::from_u32(id);
        }
        list0.1 = id;
        stage_prev.push(N::Idx::from_u32(prev0));
        stage_next.push(N::Idx::from_u32(0));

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
        cur_f[ci] = t + w;

        while next_u_cut <= u {
            cut_idx += 1;
            next_u_cut = cuts[cut_idx];
        }

        if u_end <= next_u_cut && cut_bucket[ci] == 0 {
            emit_staged(
                stage_prev,
                stage_next,
                piece_wc,
                w,
                c,
                geom.is_anchor(t),
                geom.is_anchor(u),
            );
        } else {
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
                emit_staged(
                    stage_prev,
                    stage_next,
                    piece_wc,
                    w,
                    c,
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
                    emit_staged(
                        stage_prev,
                        stage_next,
                        piece_wc,
                        sw,
                        c,
                        geom.is_anchor(st),
                        geom.is_anchor(su),
                    );
                    prev_o = o;
                }
            }
        }
    }

    // Stitch Side-0 bucket chains in L2-resident stage_prev/stage_next
    let mut prev0 = 0u32;
    for &(head, tail) in &f_a {
        if tail == 0 {
            continue;
        }
        stage_next[prev0 as usize] = N::Idx::from_u32(head);
        stage_prev[head as usize] = N::Idx::from_u32(prev0);
        prev0 = tail;
    }
    for &(head, tail) in &f_b {
        if tail == 0 {
            continue;
        }
        stage_next[prev0 as usize] = N::Idx::from_u32(head);
        stage_prev[head as usize] = N::Idx::from_u32(prev0);
        prev0 = tail;
    }
    stage_next[prev0 as usize] = N::Idx::from_u32(0);
    stage_prev[0] = N::Idx::from_u32(prev0);

    // Pass B: ONE 100% sequential write of `nodes[0..nn]`!
    let nn = piece_wc.len();
    nodes.clear();
    nodes.reserve(nn);
    nodes.push(N::from_staged(
        stage_prev[0].to_u32(),
        stage_next[0].to_u32(),
        0,
        0,
        0,
        0,
    ));
    for id in 1..nn {
        let wc = piece_wc[id];
        let w = wc >> 8;
        let c = (wc & 0xFF) as u8;
        let id32 = id as u32;
        nodes.push(N::from_staged(
            stage_prev[id].to_u32(),
            stage_next[id].to_u32(),
            id32 - 1,
            id32 + 1,
            w,
            literal44(c),
        ));
    }

    // Patch the <= 5 contiguous Side-1 range boundaries in O(1)!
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

    let initial_nodes = (nn - 1) as u64;
    short_rules.clear();
    long_rules.clear();

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let remaining = n - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_v4c::<N, true>(nodes, short_rules, long_rules, remaining)
    } else {
        eliminate_v4c::<N, false>(nodes, short_rules, long_rules, remaining)
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let short_cnt = short_rules.len() as u64;
    let long_cnt = long_rules.len() as u64;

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

    // Compact memo ONLY for long_rules (len >= 16, ~20% of steps -> ~84 KiB/blk!)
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
        let code = intern_v4c(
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
        + (stage_prev.capacity() + stage_next.capacity()) * std::mem::size_of::<N::Idx>()
        + piece_wc.capacity() * 4
        + (short_rules.capacity() + long_rules.capacity()) * 16
        + memo.capacity() * 4
        + stack.capacity() * 8
        + tmp_word.capacity()
        + rel_memos.capacity() * 8
        + pairs.capacity() * 4
        + contents.capacity() * 4;

    V4cDetail {
        initial_nodes,
        steps,
        spirals,
        short_rules: short_cnt,
        long_rules: long_cnt,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes,
    }
}

/// `v4c_endpoint_staged`: Branch-and-bound O(r) discovery + decoupled L2-hot Side-0 staging +
/// 16-byte `NarrowNode16` (5-byte inline handles) + split short/long rules + zero-dead-byte mat.
pub fn construct_v4c_endpoint_staged(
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
    let v4c = &mut scratch.v4c;
    let (detail, node_bytes, stage_bytes) = if max_nodes <= NARROW_NODES {
        let d = run_v4c_with::<NarrowNode16>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4c.narrow_nodes,
            &mut v4c.stage_prev_u16,
            &mut v4c.stage_next_u16,
            &mut v4c.piece_wc,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4c.memo,
            &mut v4c.stack,
            &mut v4c.tmp_word,
            &mut v4c.rel_memos,
            &mut v4c.pairs,
            &mut v4c.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (
            d,
            v4c.narrow_nodes.len() * std::mem::size_of::<NarrowNode16>(),
            (v4c.stage_prev_u16.len() + v4c.stage_next_u16.len()) * 2 + v4c.piece_wc.len() * 4,
        )
    } else {
        let d = run_v4c_with::<WideNode24>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut v4c.wide_nodes,
            &mut v4c.stage_prev_u32,
            &mut v4c.stage_next_u32,
            &mut v4c.piece_wc,
            &mut v4c.short_rules,
            &mut v4c.long_rules,
            &mut v4c.memo,
            &mut v4c.stack,
            &mut v4c.tmp_word,
            &mut v4c.rel_memos,
            &mut v4c.pairs,
            &mut v4c.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        (
            d,
            v4c.wide_nodes.len() * std::mem::size_of::<WideNode24>(),
            (v4c.stage_prev_u32.len() + v4c.stage_next_u32.len()) * 4 + v4c.piece_wc.len() * 4,
        )
    };
    v4c.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let tg_bytes: usize = scratch
        .v4b
        .two_grams_packed
        .iter()
        .map(|v| v.len() * 4)
        .sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let p2_bytes = node_bytes + stage_bytes;
    let p3_bytes = node_bytes
        + (v4c.short_rules.len() + v4c.long_rules.len()) * 16
        + v4c.memo.len() * 4
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = p1_bytes.max(p2_bytes).max(p3_bytes);

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: detail.steps,
        multi_nodes: detail.short_rules + detail.long_rules,
        pieces: detail.surviving_nodes,
        levels: detail.spirals,
    })
}

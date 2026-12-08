//! Anytime & selective bucket/width-stratified conjugated labelled endpoint induction.
//!
//! Standalone `#![forbid(unsafe_code)]` module under
//! `research/permutation-constructor-probes/anytime-endpoint-induction/`.
//!
//! Three exact, zero-fallback engines sharing a single consumable output contract (`AnytimeMap`):
//!   1. `anytime_prefix_suffix`: True anytime step-stoppable conjugated endpoint induction.
//!      Orders all 256 F-buckets by ascending Pass-1 leverage `count[c] / (r_F[c] + r_L[c])`
//!      (with `orig_ptr` isolated at coordinate 0), introducing <= 257 Side-1 cuts and 0 Side-0
//!      cuts. May stop after ANY number of elimination steps `t in [0, T]` (including `t = 0`
//!      or arbitrary mid-bucket interruption), producing an exact, zero-fallback labelled
//!      first-return bijection on `[0, m_t)`.
//!   2. `bkt_aux_skip_kk`: Zero-`K->K`-node auxiliary bucket endpoint induction.
//!      Given any Pass-1 bucket set `is_elim[256]`, writes all `K -> K` literal runs directly
//!      into `edges[0..m]` via an O(1) 256-entry `delta[b]` offset table (zero `OutQ`, zero
//!      linked-list nodes, zero interning) and runs endpoint elimination ONLY on runs touching
//!      `E = U_{c in E_bkt} F(c) \ {orig_ptr}`.
//!   3. `hybrid_open_bkt`: Generalizes `OpenCells`'s auxiliary exchange to a per-byte threshold
//!      `limit_of[c]`: `limit_of[c] = 0` eliminates an entire high-leverage F-bucket (zero
//!      internal Side-0 holes, zero `OutQ` pushes for byte `c`), while `limit_of[c] = L`
//!      eliminates thick runs `w > L` inside kept buckets.

use crate::constructors::MAX_BLOCK_N;
use crate::open_core::{emit_fwd, emit_fwd_4lane_online, long_slot, maximal, INLINE, LONG};
use std::time::Instant;

const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

// 64-bit word handle encoding (identical to v4d):
//   bit 63 == 0: inline 0..=7 bytes (bits 56..63 = len, bits 0..56 = LE payload)
//   bit 63 == 1: arena rule len >= 8 (bits 0..28 = id, bits 28..63 = exact byte len)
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

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (h ^ (h >> 32)) as usize
}

/// Exact consumable representation directly compatible with BOTH 4-lane forward emission
/// (`emit_fwd_4lane_online`) and 1-lane forward emission (`emit_fwd`).
/// Codes 0..256 are always pre-populated single-byte literals; codes >= 256 are multi-byte words.
#[derive(Default)]
pub struct AnytimeMap {
    pub n: usize,
    pub m: usize,
    pub mark: u32,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
}

impl AnytimeMap {
    pub fn reset_words(&mut self) {
        if self.inline16.len() < 256 {
            self.inline16.clear();
            self.inline16.extend((0..=255u8).map(|c| {
                let mut v = [0u8; INLINE];
                v[0] = c;
                v
            }));
            self.lens.clear();
            self.lens.resize(256, 1);
        } else {
            self.inline16.truncate(256);
            self.lens.truncate(256);
        }
        self.spelling.clear();
        self.extra.clear();
    }

    pub fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    pub fn dict_bytes(&self) -> usize {
        self.inline16.len() * INLINE + self.lens.len() + self.spelling.len()
    }

    pub fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict_bytes()
    }

    pub fn emit_1lane(&self, out: &mut Vec<u8>) {
        emit_fwd(
            &self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            self.n,
            self.mark,
            self.bits,
            out,
        );
    }

    pub fn emit_4lane(&mut self, lane_bufs: &mut [Vec<u8>; 4], out: &mut Vec<u8>) {
        emit_fwd_4lane_online(
            &mut self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            self.n,
            self.mark,
            self.bits,
            lane_bufs,
            out,
        );
    }

    /// Walks the marked orbit to collect `(visits, distinct_words, u1_visits, u1_bytes)`.
    pub fn orbit_metrics(&self) -> (u64, u64, u64, u64) {
        if self.m == 0 || self.n == 0 {
            return (0, 0, 0, 0);
        }
        let mask = (1u32 << self.bits) - 1;
        let mut freq = vec![0u32; self.lens.len()];
        let mut j = self.mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..self.m {
            let edge = self.edges[j as usize];
            let code = if self.extra.is_empty() {
                (edge >> self.bits) as usize
            } else {
                self.extra[j as usize] as usize
            };
            let lbyte = self.lens[code];
            let wl = if lbyte != LONG {
                usize::from(lbyte)
            } else {
                let s = u32::from_le_bytes([
                    self.inline16[code][0],
                    self.inline16[code][1],
                    self.inline16[code][2],
                    self.inline16[code][3],
                ]) as usize;
                let e = u32::from_le_bytes([
                    self.inline16[code][4],
                    self.inline16[code][5],
                    self.inline16[code][6],
                    self.inline16[code][7],
                ]) as usize;
                e - s
            };
            freq[code] += 1;
            visits += 1;
            at += wl;
            j = edge & mask;
            if j == self.mark || at >= self.n {
                break;
            }
        }
        let mut distinct = 0u64;
        let mut u1_vis = 0u64;
        let mut u1_bytes = 0u64;
        for (code, &cnt) in freq.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            distinct += 1;
            let lbyte = self.lens[code];
            let wl = if lbyte != LONG {
                u64::from(lbyte)
            } else {
                let s = u32::from_le_bytes([
                    self.inline16[code][0],
                    self.inline16[code][1],
                    self.inline16[code][2],
                    self.inline16[code][3],
                ]) as u64;
                let e = u32::from_le_bytes([
                    self.inline16[code][4],
                    self.inline16[code][5],
                    self.inline16[code][6],
                    self.inline16[code][7],
                ]) as u64;
                e - s
            };
            if cnt == 1 && wl > 1 {
                u1_vis += 1;
                u1_bytes += wl;
            }
        }
        (visits, distinct, u1_vis, u1_bytes)
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct AnytimeStats {
    pub pass1_ns: u64,
    pub build_ns: u64,
    pub elim_ns: u64,
    pub mat_ns: u64,
    pub total_ns: u64,
    pub initial_nodes: u64,
    pub steps: u64,
    pub spirals: u64,
    pub rules: u64,
    pub surviving_nodes: u64,
    pub kk_runs: u64,
    pub kk_rows: u64,
    pub elim_rows: u64,
    pub kept_rows: u64,
    pub elim_buckets: u32,
    pub peak_scratch_bytes: usize,
    pub wide_edges: bool,
}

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
fn cut0<N: NodeLinks>(nodes: &mut [N], id: u32) {
    let p = nodes[id as usize].prev0();
    let n = nodes[id as usize].next0();
    nodes[p as usize].set_next0(n);
    nodes[n as usize].set_prev0(p);
}

#[inline(always)]
fn insert_after0<N: NodeLinks>(nodes: &mut [N], after: u32, id: u32) {
    let n = nodes[after as usize].next0();
    nodes[id as usize].set_prev0(after);
    nodes[id as usize].set_next0(n);
    nodes[after as usize].set_next0(id);
    nodes[n as usize].set_prev0(id);
}

#[inline(always)]
fn insert_after1<N: NodeLinks>(nodes: &mut [N], after: u32, id: u32) {
    let n = nodes[after as usize].next1();
    nodes[id as usize].set_prev1(after);
    nodes[id as usize].set_next1(n);
    nodes[after as usize].set_next1(id);
    nodes[n as usize].set_prev1(id);
}

#[inline(always)]
fn inline_u128(short_rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG_RULE) == 0 {
        u128::from(h & INLINE_PAYLOAD_MASK)
    } else {
        let id = (h & ID_MASK) as usize;
        let r = short_rules[id];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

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

/// Anytime-stoppable tail elimination loop.
/// Eliminates AT MOST `max_elim_rows` rows and AT MOST `max_steps` steps from the tail.
/// Returns `(rows_eliminated, steps, spirals)`.
/// Exactness invariant: after ANY stop (including `max_steps == 0` or mid-bucket stop),
/// the surviving nodes form an EXACT labelled first-return bijection on `[0, n - rows_eliminated)`.
fn eliminate_anytime<N: NodeLinks, const SPIRALS: bool>(
    nodes: &mut [N],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    max_elim_rows: u32,
    max_steps: u64,
) -> (u32, u64, u64) {
    let mut left = max_elim_rows;
    let mut steps = 0u64;
    let mut spirals = 0u64;
    while left > 0 && steps < max_steps {
        let x = nodes[0].prev0();
        let y = nodes[0].prev1();
        let aw = nodes[x as usize].width();
        let bw = nodes[y as usize].width();
        if SPIRALS && x != y {
            if aw > bw && nodes[y as usize].prev1() == x && aw > 2 * bw {
                let q_raw = (aw - 1) / bw;
                let q = q_raw.min(left / bw);
                if q >= 2 {
                    let tail = power7_split(short_rules, long_rules, nodes[x as usize].word(), q);
                    let w_new =
                        join7_split(short_rules, long_rules, nodes[y as usize].word(), tail);
                    nodes[y as usize].set_word(w_new);
                    nodes[x as usize].set_width(aw - q * bw);
                    left -= q * bw;
                    steps += 1;
                    spirals += 1;
                    continue;
                }
            }
            if aw < bw && nodes[x as usize].prev0() == y && bw > 2 * aw {
                let q_raw = (bw - 1) / aw;
                let q = q_raw.min(left / aw);
                if q >= 2 {
                    let head = power7_split(short_rules, long_rules, nodes[y as usize].word(), q);
                    let w_new =
                        join7_split(short_rules, long_rules, head, nodes[x as usize].word());
                    nodes[x as usize].set_word(w_new);
                    nodes[y as usize].set_width(bw - q * aw);
                    left -= q * aw;
                    steps += 1;
                    spirals += 1;
                    continue;
                }
            }
        }
        let w = aw.min(bw);
        if w > left {
            // Stopping strictly inside a wide tail interval would leave a partial row unless
            // we split at `left`; in exact anytime mode, stop before overshooting `left`
            // (preserving exactness on `[0, n - (max_elim_rows - left))`).
            break;
        }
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
    (max_elim_rows - left, steps, spirals)
}

#[allow(clippy::too_many_arguments)]
fn expand_to_tmp(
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

/// Interns a word handle into `AnytimeMap` (`0..256` literals pre-populated; `>= 256` words).
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_anytime(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &mut [u32],
    pairs: &mut [u32],
    contents: &mut [u32],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut AnytimeMap,
) -> u32 {
    if (handle & TAG_RULE) == 0 {
        let len = (handle >> 56) as usize;
        if len == 1 {
            return (handle & 0xFF) as u32;
        }
        let buf = handle.to_le_bytes();
        let bytes = &buf[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        if prev != 0 {
            let old = (prev - 1) as usize;
            let ol = rep.lens[old] as usize;
            if ol == len && &rep.inline16[old][..ol] == bytes {
                return prev - 1;
            }
        }
        let mut slot = [0u8; INLINE];
        slot[..len].copy_from_slice(bytes);
        let c = rep.inline16.len() as u32;
        rep.inline16.push(slot);
        rep.lens.push(len as u8);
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
        let mut slot = [0u8; INLINE];
        slot[0..8].copy_from_slice(&r[0].to_le_bytes());
        slot[8..16].copy_from_slice(&r[1].to_le_bytes());
        let bytes = &slot[..len];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        if prev != 0 {
            let old = (prev - 1) as usize;
            let ol = rep.lens[old] as usize;
            if ol == len && &rep.inline16[old][..ol] == bytes {
                pairs[pslot] = pkey;
                pairs[pslot + 1] = prev - 1;
                return prev - 1;
            }
        }
        let c = rep.inline16.len() as u32;
        rep.inline16.push(slot);
        rep.lens.push(len as u8);
        contents[cslot] = c + 1;
        c
    } else if len == INLINE {
        expand_to_tmp(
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
        if prev != 0 {
            let old = (prev - 1) as usize;
            let ol = rep.lens[old] as usize;
            if ol == INLINE && &rep.inline16[old][..INLINE] == bytes {
                pairs[pslot] = pkey;
                pairs[pslot + 1] = prev - 1;
                return prev - 1;
            }
        }
        let mut slot = [0u8; INLINE];
        slot.copy_from_slice(bytes);
        let c = rep.inline16.len() as u32;
        rep.inline16.push(slot);
        rep.lens.push(INLINE as u8);
        contents[cslot] = c + 1;
        c
    } else {
        let m = memo[id as usize];
        if m != u32::MAX {
            let start = m as usize;
            let bytes = &rep.spelling[start..start + len];
            let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
            let prev = contents[cslot];
            if prev != 0 {
                let old = (prev - 1) as usize;
                if rep.lens[old] == LONG {
                    let os = u32::from_le_bytes([
                        rep.inline16[old][0],
                        rep.inline16[old][1],
                        rep.inline16[old][2],
                        rep.inline16[old][3],
                    ]) as usize;
                    let oe = u32::from_le_bytes([
                        rep.inline16[old][4],
                        rep.inline16[old][5],
                        rep.inline16[old][6],
                        rep.inline16[old][7],
                    ]) as usize;
                    if oe - os == len && &rep.spelling[os..oe] == bytes {
                        pairs[pslot] = pkey;
                        pairs[pslot + 1] = prev - 1;
                        return prev - 1;
                    }
                }
            }
            let c = rep.inline16.len() as u32;
            rep.inline16.push(long_slot(m, m + len as u32));
            rep.lens.push(LONG);
            contents[cslot] = c + 1;
            c
        } else {
            expand_to_tmp(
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
            let mut hit: Option<(u32, u32)> = None;
            if prev != 0 {
                let old = (prev - 1) as usize;
                if rep.lens[old] == LONG {
                    let os = u32::from_le_bytes([
                        rep.inline16[old][0],
                        rep.inline16[old][1],
                        rep.inline16[old][2],
                        rep.inline16[old][3],
                    ]);
                    let oe = u32::from_le_bytes([
                        rep.inline16[old][4],
                        rep.inline16[old][5],
                        rep.inline16[old][6],
                        rep.inline16[old][7],
                    ]);
                    if (oe - os) as usize == len && &rep.spelling[os as usize..oe as usize] == bytes
                    {
                        hit = Some((prev - 1, os));
                    }
                }
            }
            let (c, base_start) = if let Some((old_code, old_start)) = hit {
                (old_code, old_start)
            } else {
                let start = rep.spelling.len() as u32;
                rep.spelling.extend_from_slice(bytes);
                let c = rep.inline16.len() as u32;
                rep.inline16.push(long_slot(start, start + len as u32));
                rep.lens.push(LONG);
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

pub struct AnytimeScratch {
    pub run_pos: Vec<u32>,
    pub run_byte: Vec<u8>,
    pub narrow: Vec<NarrowNode>,
    pub wide: Vec<WideNode>,
    pub short_rules: Vec<[u64; 2]>,
    pub long_rules: Vec<[u64; 2]>,
    pub memo: Vec<u32>,
    pub stack: Vec<u64>,
    pub tmp_word: Vec<u8>,
    pub rel_memos: Vec<(u32, u32)>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    // For auxiliary K->K skipping:
    pub entries: Vec<(u32, u32)>, // (kept_src, width)
    pub exits: Vec<(u32, u32)>,   // (kept_dst, width)
    // Bucket census arrays:
    pub counts: [u32; 256],
    pub starts: [u32; 256],
    pub r_f: [u32; 256],
    pub r_l: [u32; 256],
}

impl Default for AnytimeScratch {
    fn default() -> Self {
        Self {
            run_pos: Vec::new(),
            run_byte: Vec::new(),
            narrow: Vec::new(),
            wide: Vec::new(),
            short_rules: Vec::new(),
            long_rules: Vec::new(),
            memo: Vec::new(),
            stack: Vec::new(),
            tmp_word: Vec::new(),
            rel_memos: Vec::new(),
            pairs: Vec::new(),
            contents: Vec::new(),
            entries: Vec::new(),
            exits: Vec::new(),
            counts: [0u32; 256],
            starts: [0u32; 256],
            r_f: [0u32; 256],
            r_l: [0u32; 256],
        }
    }
}

impl AnytimeScratch {
    fn peak_bytes(&self, is_narrow: bool) -> usize {
        let node_b = if is_narrow {
            self.narrow.len() * std::mem::size_of::<NarrowNode>()
        } else {
            self.wide.len() * std::mem::size_of::<WideNode>()
        };
        self.run_pos.len() * 4
            + self.run_byte.len()
            + node_b
            + (self.short_rules.len() + self.long_rules.len()) * 16
            + self.memo.len() * 4
            + self.stack.len() * 8
            + self.tmp_word.len()
            + self.rel_memos.len() * 8
            + self.pairs.len() * 4
            + self.contents.len() * 4
            + (self.entries.len() + self.exits.len()) * 8
    }
}

/// Pass 1: extract maximal L-runs and exact per-bucket census `(counts, starts, r_F, r_L)`.
/// Zero oracle, O(r) time.
pub fn pass1_bucket_census(
    records: &[u16],
    n: usize,
    sc: &mut AnytimeScratch,
) -> Result<(), &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length");
    }
    sc.run_pos.clear();
    sc.run_byte.clear();
    sc.counts = [0u32; 256];
    sc.r_f = [0u32; 256];
    sc.r_l = [0u32; 256];
    maximal(records, |c, pos, w| {
        let ci = usize::from(c);
        sc.run_pos.push(pos);
        sc.run_byte.push(c);
        sc.counts[ci] += w;
        sc.r_f[ci] += 1;
    });
    let total: u32 = sc.counts.iter().sum();
    if total as usize != n {
        return Err("record sum mismatch");
    }
    sc.run_pos.push(n as u32);
    let mut sum = 0u32;
    for c in 0..256 {
        sc.starts[c] = sum;
        sum += sc.counts[c];
    }
    // Single monotone scan of maximal runs to count `r_L[b]` (runs intersecting F-bucket b in L).
    let mut bkt_end = [n as u32; 256];
    bkt_end[..255].copy_from_slice(&sc.starts[1..256]);
    let mut u_bkt = 0usize;
    let r = sc.run_byte.len();
    for j in 0..r {
        let u = sc.run_pos[j];
        let u_end = sc.run_pos[j + 1];
        while u_bkt < 255 && u >= bkt_end[u_bkt] {
            u_bkt += 1;
        }
        sc.r_l[u_bkt] += 1;
        let mut b = u_bkt;
        while b < 255 && u_end > bkt_end[b] {
            b += 1;
            if sc.counts[b] > 0 {
                sc.r_l[b] += 1;
            }
        }
    }
    Ok(())
}

/// Computes bucket permutation `order[0..256]` sorted by ascending Pass-1 leverage
/// `counts[c] / (r_F[c] + r_L[c])` (empty buckets first, highest-leverage buckets at tail).
pub fn order_buckets_by_leverage(
    counts: &[u32; 256],
    r_f: &[u32; 256],
    r_l: &[u32; 256],
) -> [u8; 256] {
    let mut order = [0u8; 256];
    for (i, slot) in order.iter_mut().enumerate() {
        *slot = i as u8;
    }
    order.sort_by(|&a, &b| {
        let ca = u64::from(counts[usize::from(a)]);
        let cb = u64::from(counts[usize::from(b)]);
        let da = u64::from(r_f[usize::from(a)] + r_l[usize::from(a)]).max(1);
        let db = u64::from(r_f[usize::from(b)] + r_l[usize::from(b)]).max(1);
        // Empty buckets first; then ascending ca/da <=> ca*db vs cb*da.
        match (ca == 0, cb == 0) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (true, true) => a.cmp(&b),
            (false, false) => (ca * db).cmp(&(cb * da)).then_with(|| a.cmp(&b)),
        }
    });
    order
}

/// Pass-1 deterministic bucket selector: selects `is_elim[c] = true` iff
/// `counts[c] > 0` and `counts[c] * denom_scale >= num_scale * (r_F[c] + r_L[c])`,
/// i.e. `leverage(c) >= num_scale / denom_scale`.
pub fn select_buckets_by_leverage(
    counts: &[u32; 256],
    r_f: &[u32; 256],
    r_l: &[u32; 256],
    num_scale: u64,
    denom_scale: u64,
) -> ([bool; 256], u32) {
    let mut is_elim = [false; 256];
    let mut n_elim = 0u32;
    for c in 0..256 {
        let cnt = u64::from(counts[c]);
        if cnt == 0 {
            continue;
        }
        let deg = u64::from(r_f[c] + r_l[c]).max(1);
        if cnt * denom_scale >= num_scale * deg {
            is_elim[c] = true;
            n_elim += 1;
        }
    }
    (is_elim, n_elim)
}

/// Stopping rule for true anytime prefix-suffix endpoint induction.
#[derive(Clone, Copy, Debug)]
pub enum AnytimeStop {
    /// Stop after at most `max_steps` elimination steps (`0` = exact initial state).
    Steps(u64),
    /// Eliminate at most `num / den` fraction of `n - 1` rows from the high-leverage tail.
    ElimFrac(u64, u64),
    /// Eliminate all suffix buckets whose leverage `>= num / den` (exact bucket-aligned stop).
    Leverage(u64, u64),
    /// Eliminate all rows except `orig_ptr` (total contraction to 1 row).
    AllButOrig,
}

fn assign_bottom_dense<N: NodeLinks>(nodes: &mut [N], m: u32) {
    let mut pos = 0u32;
    let mut id = nodes[0].next1();
    while id != 0 {
        let nxt = nodes[id as usize].next1();
        let w = nodes[id as usize].width();
        nodes[id as usize].set_bottom(pos);
        pos += w;
        id = nxt;
    }
    debug_assert_eq!(pos, m);
}

#[allow(clippy::too_many_arguments)]
fn run_anytime_prefix_suffix_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    counts: &[u32; 256],
    order: &[u8; 256],
    n: u32,
    orig_ptr: u32,
    max_elim_rows: u32,
    max_steps: u64,
    nodes: &mut Vec<N>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    rep: &mut AnytimeMap,
    stats: &mut AnytimeStats,
) {
    let t_bld0 = Instant::now();
    let r = run_byte.len();

    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);

    // Bucket containing orig_ptr: split orig_ptr out into slot 256 (placed at coordinate 0)
    // so orig_ptr is ALWAYS at coordinate 0 and can never be eliminated by any suffix stop!
    let orig_bkt = starts.partition_point(|&s| s <= orig_ptr).saturating_sub(1);
    let orig_is_first_bkt = order.iter().position(|&b| usize::from(b) == orig_bkt) == Some(0);
    let isolate_orig = !orig_is_first_bkt || orig_ptr > starts[orig_bkt];

    let max_nodes = r + 260 + 8;
    nodes.clear();
    nodes.reserve(max_nodes);
    nodes.push(N::default()); // sentinel 0

    // 256 buckets + slot 256 for isolated orig_ptr (at coordinate 0)
    let mut f_list = [(0u32, 0u32); 257];
    let mut l_list = [(0u32, 0u32); 257];
    let mut cur_f = *starts;
    let mut widest = 0u32;

    let mut push_node = |nodes: &mut Vec<N>, w: u32, lit: u64, f_slot: usize, l_slot: usize| {
        let id = nodes.len() as u32;
        if w > widest {
            widest = w;
        }
        let mut node = N::default();
        node.set_width(w);
        node.set_word(lit);
        let p0 = f_list[f_slot].1;
        node.set_prev0(p0);
        let p1 = l_list[l_slot].1;
        node.set_prev1(p1);
        nodes.push(node);
        if p0 == 0 {
            f_list[f_slot].0 = id;
        } else {
            nodes[p0 as usize].set_next0(id);
        }
        f_list[f_slot].1 = id;
        if p1 == 0 {
            l_list[l_slot].0 = id;
        } else {
            nodes[p1 as usize].set_next1(id);
        }
        l_list[l_slot].1 = id;
    };

    let mut u_bkt = 0usize;
    for j in 0..r {
        let u0 = run_pos[j];
        let u_end = run_pos[j + 1];
        let w = u_end - u0;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t0 = cur_f[ci];
        let t_end = t0 + w;
        cur_f[ci] = t_end;
        let lit = literal(c);

        while u_bkt < 255 && u0 >= bkt_end[u_bkt] {
            u_bkt += 1;
        }

        let f_has_orig = isolate_orig && ci == orig_bkt && orig_ptr >= t0 && orig_ptr < t_end;
        let l_has_orig = isolate_orig && orig_ptr >= u0 && orig_ptr < u_end;
        let l_crosses_bkt = u_end > bkt_end[u_bkt];

        if !f_has_orig && !l_has_orig && !l_crosses_bkt {
            push_node(nodes, w, lit, ci, u_bkt);
        } else {
            // Collect exact split offsets in 0..=w.
            let mut cur_off = 0u32;
            let mut lb = u_bkt;
            while cur_off < w {
                let cur_t = t0 + cur_off;
                let cur_u = u0 + cur_off;
                while lb < 255 && cur_u >= bkt_end[lb] {
                    lb += 1;
                }
                let mut nxt = w;
                let b_rem = bkt_end[lb].saturating_sub(cur_u);
                if b_rem > 0 && cur_off + b_rem < nxt {
                    nxt = cur_off + b_rem;
                }
                if isolate_orig {
                    if cur_t < orig_ptr && orig_ptr < t_end {
                        nxt = nxt.min(orig_ptr - t0);
                    } else if cur_t == orig_ptr {
                        nxt = nxt.min(cur_off + 1);
                    }
                    if cur_u < orig_ptr && orig_ptr < u_end {
                        nxt = nxt.min(orig_ptr - u0);
                    } else if cur_u == orig_ptr {
                        nxt = nxt.min(cur_off + 1);
                    }
                }
                let sw = nxt - cur_off;
                let f_slot = if isolate_orig && cur_t == orig_ptr {
                    256
                } else {
                    ci
                };
                let l_slot = if isolate_orig && cur_u == orig_ptr {
                    256
                } else {
                    lb
                };
                push_node(nodes, sw, lit, f_slot, l_slot);
                cur_off = nxt;
            }
        }
    }

    // Stitch Side 0 and Side 1 in identical conjugated order:
    // slot 256 (isolated orig_ptr, if used), followed by order[0..256].
    let mut prev0 = 0u32;
    let mut prev1 = 0u32;
    if isolate_orig {
        let (h0, t0) = f_list[256];
        if t0 != 0 {
            nodes[prev0 as usize].set_next0(h0);
            nodes[h0 as usize].set_prev0(prev0);
            prev0 = t0;
        }
        let (h1, t1) = l_list[256];
        if t1 != 0 {
            nodes[prev1 as usize].set_next1(h1);
            nodes[h1 as usize].set_prev1(prev1);
            prev1 = t1;
        }
    }
    for &b in order.iter() {
        let bi = usize::from(b);
        if counts[bi] == 0 {
            continue;
        }
        let (h0, t0) = f_list[bi];
        if t0 != 0 {
            nodes[prev0 as usize].set_next0(h0);
            nodes[h0 as usize].set_prev0(prev0);
            prev0 = t0;
        }
        let (h1, t1) = l_list[bi];
        if t1 != 0 {
            nodes[prev1 as usize].set_next1(h1);
            nodes[h1 as usize].set_prev1(prev1);
            prev1 = t1;
        }
    }
    nodes[prev0 as usize].set_next0(0);
    nodes[0].set_prev0(prev0);
    nodes[prev1 as usize].set_next1(0);
    nodes[0].set_prev1(prev1);

    stats.initial_nodes = (nodes.len() - 1) as u64;
    short_rules.clear();
    long_rules.clear();
    let t_bld1 = Instant::now();
    stats.build_ns = t_bld1.duration_since(t_bld0).as_nanos() as u64;

    // Eliminate suffix rows up to max_elim_rows and max_steps.
    let (eliminated, steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_anytime::<N, true>(nodes, short_rules, long_rules, max_elim_rows, max_steps)
    } else {
        eliminate_anytime::<N, false>(nodes, short_rules, long_rules, max_elim_rows, max_steps)
    };
    let t_elim1 = Instant::now();
    stats.elim_ns = t_elim1.duration_since(t_bld1).as_nanos() as u64;
    stats.steps = steps;
    stats.spirals = spirals;
    stats.rules = (short_rules.len() + long_rules.len()) as u64;
    stats.elim_rows = u64::from(eliminated);

    let m = (n - eliminated) as usize;
    stats.kept_rows = m as u64;
    assign_bottom_dense(nodes, m as u32);

    let bits = (32 - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
    // Reserve bit 31 for 4-lane TAG when possible (same convention as OpenCore).
    let code_cap = if bits < 31 { 1u32 << (31 - bits) } else { 0 };
    rep.n = n as usize;
    rep.m = m;
    rep.mark = if isolate_orig {
        0
    } else {
        orig_ptr - starts[orig_bkt]
    };
    rep.bits = bits;
    rep.reset_words();
    rep.edges.resize(m, 0);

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

    let mut wide = false;
    let mut surviving = 0u64;
    let mut k = 0usize;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving += 1;
        let w = nodes[id as usize].width() as usize;
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        let code = intern_anytime(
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
            rep.extra.resize(m, 0);
            let mask = (1u32 << bits) - 1;
            for i in 0..k {
                let edge = rep.edges[i];
                rep.extra[i] = edge >> bits;
                rep.edges[i] = edge & mask;
            }
        }
        if !wide {
            let shifted = code << bits;
            for d in 0..w {
                rep.edges[k + d] = shifted | (dst + d as u32);
            }
        } else {
            for d in 0..w {
                rep.edges[k + d] = dst + d as u32;
                rep.extra[k + d] = code;
            }
        }
        k += w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(k, m);

    let t_mat1 = Instant::now();
    stats.mat_ns = t_mat1.duration_since(t_elim1).as_nanos() as u64;
    stats.surviving_nodes = surviving;
    stats.wide_edges = wide;
}

/// Engine 1: True anytime prefix-suffix conjugated endpoint induction.
pub fn construct_anytime_prefix_suffix(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    stop: AnytimeStop,
    sc: &mut AnytimeScratch,
    rep: &mut AnytimeMap,
) -> Result<AnytimeStats, &'static str> {
    if n == 0 || n > MAX_BLOCK_N || (orig_ptr as usize) >= n {
        return Err("invalid block parameters");
    }
    let t0 = Instant::now();
    pass1_bucket_census(records, n, sc)?;
    let order = order_buckets_by_leverage(&sc.counts, &sc.r_f, &sc.r_l);
    let t1 = Instant::now();

    let n32 = n as u32;
    let orig_bkt = sc
        .starts
        .partition_point(|&s| s <= orig_ptr)
        .saturating_sub(1);
    let orig_is_first_bkt = order.iter().position(|&b| usize::from(b) == orig_bkt) == Some(0);
    let isolate_orig = !orig_is_first_bkt || orig_ptr > sc.starts[orig_bkt];
    let max_possible = n32 - 1;

    let (max_elim_rows, max_steps, elim_bkts) = match stop {
        AnytimeStop::Steps(ms) => (max_possible, ms, 0u32),
        AnytimeStop::ElimFrac(num, den) => {
            let rows = ((u64::from(max_possible) * num) / den.max(1)) as u32;
            (rows.min(max_possible), u64::MAX, 0u32)
        }
        AnytimeStop::Leverage(num, den) => {
            // Walk from tail of `order` while bucket leverage >= num/den.
            let mut rows = 0u32;
            let mut nb = 0u32;
            for &b in order.iter().rev() {
                let bi = usize::from(b);
                let cnt = u64::from(sc.counts[bi]);
                if cnt == 0 {
                    continue;
                }
                let deg = u64::from(sc.r_f[bi] + sc.r_l[bi]).max(1);
                if cnt * den >= num * deg {
                    let mut take = sc.counts[bi];
                    if isolate_orig && bi == orig_bkt {
                        take -= 1;
                    } else if !isolate_orig && bi == orig_bkt {
                        // Never eliminate orig_ptr's bucket if not isolated
                        break;
                    }
                    rows += take;
                    nb += 1;
                } else {
                    break;
                }
            }
            (rows.min(max_possible), u64::MAX, nb)
        }
        AnytimeStop::AllButOrig => (max_possible, u64::MAX, 256),
    };

    let mut stats = AnytimeStats {
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        elim_buckets: elim_bkts,
        ..Default::default()
    };

    let r = sc.run_byte.len();
    let use_narrow = r + 268 < NARROW_NODES;
    if use_narrow {
        run_anytime_prefix_suffix_with::<NarrowNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            &sc.counts,
            &order,
            n32,
            orig_ptr,
            max_elim_rows,
            max_steps,
            &mut sc.narrow,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            rep,
            &mut stats,
        );
    } else {
        run_anytime_prefix_suffix_with::<WideNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            &sc.counts,
            &order,
            n32,
            orig_ptr,
            max_elim_rows,
            max_steps,
            &mut sc.wide,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            rep,
            &mut stats,
        );
    }

    stats.total_ns = Instant::now().duration_since(t0).as_nanos() as u64;
    stats.peak_scratch_bytes = sc.peak_bytes(use_narrow);
    Ok(stats)
}

/// Engine 2: Zero-`K->K`-node Auxiliary Bucket Endpoint Induction (`bkt_aux_skip_kk`).
///
/// For any Pass-1 bucket selection `is_elim[256]`:
///   - `K -> K` literal runs never enter the linked list; written directly into `edges[0..m]`
///     via an O(1) 256-entry `delta[b]` offset table.
///   - Only `K -> E`, `E -> K`, and `E -> E` pieces enter the auxiliary interval exchange.
///   - Surviving Side-0 and Side-1 intervals are guaranteed sub-intervals of single `entries`
///     and `exits` pieces (checked by debug_assert), giving exact kept source/destination
///     coordinates without any rank table or fallback.
#[allow(clippy::too_many_arguments)]
fn run_bkt_aux_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    counts: &[u32; 256],
    is_elim: &[bool; 256],
    n: u32,
    orig_ptr: u32,
    nodes: &mut Vec<N>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    entries: &mut Vec<(u32, u32)>,
    exits: &mut Vec<(u32, u32)>,
    rep: &mut AnytimeMap,
    stats: &mut AnytimeStats,
) {
    let t_bld0 = Instant::now();
    let r = run_byte.len();

    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);

    let orig_bkt = starts.partition_point(|&s| s <= orig_ptr).saturating_sub(1);
    let orig_outside = is_elim[orig_bkt];

    // Precompute O(1) kept-coordinate map `delta[b]` and `m = |K|`.
    let mut delta = [0u32; 256];
    let mut m32 = if orig_outside { 1u32 } else { 0u32 };
    let mut elim_rows = 0u32;
    let mut elim_bkts = 0u32;
    for b in 0..256 {
        let cnt = counts[b];
        if cnt == 0 {
            continue;
        }
        if is_elim[b] {
            elim_rows += cnt;
            elim_bkts += 1;
        } else {
            delta[b] = m32.wrapping_sub(starts[b]);
            m32 += cnt;
        }
    }
    if orig_outside {
        elim_rows -= 1;
    }
    debug_assert_eq!(m32 + elim_rows, n);

    let m = m32 as usize;
    let bits = (32 - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
    let code_cap = if bits < 31 { 1u32 << (31 - bits) } else { 0 };
    let mark = if orig_outside {
        0
    } else {
        orig_ptr.wrapping_add(delta[orig_bkt])
    };

    rep.n = n as usize;
    rep.m = m;
    rep.mark = mark;
    rep.bits = bits;
    rep.reset_words();
    rep.edges.resize(m, 0);

    // Fast path: nothing eliminated at all -> pure K->K direct literal wiring!
    if elim_rows == 0 {
        let mut cur_f = *starts;
        let mut u_bkt = 0usize;
        let mut kk_runs = 0u64;
        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];
            let ci = usize::from(c);
            let t = cur_f[ci];
            cur_f[ci] = t + w;
            while u_bkt < 255 && u >= bkt_end[u_bkt] {
                u_bkt += 1;
            }
            let shifted = u32::from(c) << bits;
            let t_k = t.wrapping_add(delta[ci]) as usize;
            let u_k = u.wrapping_add(delta[u_bkt]);
            // Note: u..u_end might cross bkt boundary, but if elim_rows == 0 delta[b]==0 for all b!
            for d in 0..w as usize {
                rep.edges[t_k + d] = shifted | (u_k + d as u32);
            }
            kk_runs += 1;
        }
        let t_end = Instant::now();
        stats.build_ns = t_end.duration_since(t_bld0).as_nanos() as u64;
        stats.kk_runs = kk_runs;
        stats.kk_rows = u64::from(n);
        stats.kept_rows = u64::from(n);
        return;
    }

    nodes.clear();
    nodes.push(N::default()); // sentinel 0
    entries.clear();
    exits.clear();

    // Side 0 lists:
    //   entry_list: (head, tail) of all K->E pieces (prefix [0, m_io))
    //   f_elim[c]:  (head, tail) of all E->K and E->E pieces in bucket c (suffix)
    // Side 1 lists:
    //   exit_list:  (head, tail) of all E->K pieces (prefix [0, m_io))
    //   l_elim[b]:  (head, tail) of all K->E and E->E pieces in L-bucket b (suffix)
    let mut entry_list = (0u32, 0u32);
    let mut exit_list = (0u32, 0u32);
    let mut f_elim = [(0u32, 0u32); 256];
    let mut l_elim = [(0u32, 0u32); 256];

    let mut cur_f = *starts;
    let mut u_bkt = 0usize;
    let mut widest = 0u32;
    let mut kk_runs = 0u64;
    let mut kk_rows = 0u64;

    let mut handle_piece = |nodes: &mut Vec<N>,
                            edges: &mut [u32],
                            entries: &mut Vec<(u32, u32)>,
                            exits: &mut Vec<(u32, u32)>,
                            w: u32,
                            c: u8,
                            ci: usize,
                            lb: usize,
                            st: u32,
                            su: u32| {
        let in_e_f = is_elim[ci] && !(orig_outside && st == orig_ptr);
        let in_e_l = is_elim[lb] && !(orig_outside && su == orig_ptr);
        if !in_e_f && !in_e_l {
            // K -> K: write directly to edges[0..m], zero linked-list nodes!
            let src = if orig_outside && st == orig_ptr {
                0usize
            } else {
                st.wrapping_add(delta[ci]) as usize
            };
            let dst = if orig_outside && su == orig_ptr {
                0u32
            } else {
                su.wrapping_add(delta[lb])
            };
            let shifted = u32::from(c) << bits;
            for d in 0..w as usize {
                edges[src + d] = shifted | (dst + d as u32);
            }
            kk_runs += 1;
            kk_rows += u64::from(w);
            return;
        }
        let id = nodes.len() as u32;
        if w > widest {
            widest = w;
        }
        let mut node = N::default();
        node.set_width(w);
        node.set_word(literal(c));

        // Link Side 0
        let list0 = if !in_e_f {
            let src = if orig_outside && st == orig_ptr {
                0u32
            } else {
                st.wrapping_add(delta[ci])
            };
            entries.push((src, w));
            &mut entry_list
        } else {
            &mut f_elim[ci]
        };
        let p0 = list0.1;
        node.set_prev0(p0);

        // Link Side 1
        let list1 = if !in_e_l {
            let dst = if orig_outside && su == orig_ptr {
                0u32
            } else {
                su.wrapping_add(delta[lb])
            };
            exits.push((dst, w));
            &mut exit_list
        } else {
            &mut l_elim[lb]
        };
        let p1 = list1.1;
        node.set_prev1(p1);

        nodes.push(node);
        if p0 == 0 {
            list0.0 = id;
        } else {
            nodes[p0 as usize].set_next0(id);
        }
        list0.1 = id;

        if p1 == 0 {
            list1.0 = id;
        } else {
            nodes[p1 as usize].set_next1(id);
        }
        list1.1 = id;
    };

    for j in 0..r {
        let u0 = run_pos[j];
        let u_end = run_pos[j + 1];
        let w = u_end - u0;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t0 = cur_f[ci];
        let t_end = t0 + w;
        cur_f[ci] = t_end;

        while u_bkt < 255 && u0 >= bkt_end[u_bkt] {
            u_bkt += 1;
        }

        let f_has_orig = orig_outside && ci == orig_bkt && orig_ptr >= t0 && orig_ptr < t_end;
        let l_has_orig = orig_outside && orig_ptr >= u0 && orig_ptr < u_end;
        let l_crosses_bkt = u_end > bkt_end[u_bkt];

        if !f_has_orig && !l_has_orig && !l_crosses_bkt {
            handle_piece(
                nodes,
                &mut rep.edges,
                entries,
                exits,
                w,
                c,
                ci,
                u_bkt,
                t0,
                u0,
            );
        } else {
            let mut cur_off = 0u32;
            let mut lb = u_bkt;
            while cur_off < w {
                let cur_t = t0 + cur_off;
                let cur_u = u0 + cur_off;
                while lb < 255 && cur_u >= bkt_end[lb] {
                    lb += 1;
                }
                let mut nxt = w;
                let b_rem = bkt_end[lb].saturating_sub(cur_u);
                if b_rem > 0 && cur_off + b_rem < nxt {
                    nxt = cur_off + b_rem;
                }
                if orig_outside {
                    if cur_t < orig_ptr && orig_ptr < t_end {
                        nxt = nxt.min(orig_ptr - t0);
                    } else if cur_t == orig_ptr {
                        nxt = nxt.min(cur_off + 1);
                    }
                    if cur_u < orig_ptr && orig_ptr < u_end {
                        nxt = nxt.min(orig_ptr - u0);
                    } else if cur_u == orig_ptr {
                        nxt = nxt.min(cur_off + 1);
                    }
                }
                let sw = nxt - cur_off;
                handle_piece(
                    nodes,
                    &mut rep.edges,
                    entries,
                    exits,
                    sw,
                    c,
                    ci,
                    lb,
                    cur_t,
                    cur_u,
                );
                cur_off = nxt;
            }
        }
    }

    // Stitch Side 0: entry_list followed by f_elim[b] for eliminated buckets b
    let mut prev0 = 0u32;
    if entry_list.1 != 0 {
        nodes[0].set_next0(entry_list.0);
        nodes[entry_list.0 as usize].set_prev0(0);
        prev0 = entry_list.1;
    }
    let mut prev1 = 0u32;
    if exit_list.1 != 0 {
        nodes[0].set_next1(exit_list.0);
        nodes[exit_list.0 as usize].set_prev1(0);
        prev1 = exit_list.1;
    }
    for b in 0..256 {
        if !is_elim[b] || counts[b] == 0 {
            continue;
        }
        let (h0, t0) = f_elim[b];
        if t0 != 0 {
            nodes[prev0 as usize].set_next0(h0);
            nodes[h0 as usize].set_prev0(prev0);
            prev0 = t0;
        }
        let (h1, t1) = l_elim[b];
        if t1 != 0 {
            nodes[prev1 as usize].set_next1(h1);
            nodes[h1 as usize].set_prev1(prev1);
            prev1 = t1;
        }
    }
    nodes[prev0 as usize].set_next0(0);
    nodes[0].set_prev0(prev0);
    nodes[prev1 as usize].set_next1(0);
    nodes[0].set_prev1(prev1);

    stats.initial_nodes = (nodes.len() - 1) as u64;
    stats.kk_runs = kk_runs;
    stats.kk_rows = kk_rows;
    stats.elim_buckets = elim_bkts;
    stats.elim_rows = u64::from(elim_rows);
    stats.kept_rows = u64::from(m32);

    short_rules.clear();
    long_rules.clear();
    let t_bld1 = Instant::now();
    stats.build_ns = t_bld1.duration_since(t_bld0).as_nanos() as u64;

    // Eliminate all `elim_rows` suffix rows of the auxiliary exchange!
    let (eliminated, steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_anytime::<N, true>(nodes, short_rules, long_rules, elim_rows, u64::MAX)
    } else {
        eliminate_anytime::<N, false>(nodes, short_rules, long_rules, elim_rows, u64::MAX)
    };
    debug_assert_eq!(eliminated, elim_rows);
    let t_elim1 = Instant::now();
    stats.elim_ns = t_elim1.duration_since(t_bld1).as_nanos() as u64;
    stats.steps = steps;
    stats.spirals = spirals;
    stats.rules = (short_rules.len() + long_rules.len()) as u64;

    // Walk surviving Side 1 with `exits` cursor: stamp exact kept destination `dst` onto each node.
    // Every surviving Side-1 node is guaranteed a sub-interval of ONE exit piece!
    {
        let mut ex_idx = 0usize;
        let mut ex_dst = 0u32;
        let mut ex_rem = 0u32;
        let mut id = nodes[0].next1();
        while id != 0 {
            let nxt = nodes[id as usize].next1();
            let w = nodes[id as usize].width();
            while ex_rem == 0 {
                let (d, rw) = exits[ex_idx];
                ex_idx += 1;
                ex_dst = d;
                ex_rem = rw;
            }
            debug_assert!(w <= ex_rem, "surviving Side-1 band straddled exit boundary");
            nodes[id as usize].set_bottom(ex_dst);
            ex_dst += w;
            ex_rem -= w;
            id = nxt;
        }
        debug_assert_eq!(ex_rem, 0);
        debug_assert_eq!(ex_idx, exits.len());
    }

    // Prepare interning tables.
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

    // Walk surviving Side 0 with `entries` cursor: write kept `K -> E ... -> K` edges directly!
    let mut wide = false;
    let mut surviving = 0u64;
    let mut en_idx = 0usize;
    let mut en_src = 0u32;
    let mut en_rem = 0u32;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving += 1;
        let w = nodes[id as usize].width();
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        while en_rem == 0 {
            let (s, rw) = entries[en_idx];
            en_idx += 1;
            en_src = s;
            en_rem = rw;
        }
        debug_assert!(
            w <= en_rem,
            "surviving Side-0 band straddled entry boundary"
        );
        let code = intern_anytime(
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
            rep.extra.resize(m, 0);
            let mask = (1u32 << bits) - 1;
            for i in 0..m {
                let edge = rep.edges[i];
                rep.extra[i] = edge >> bits;
                rep.edges[i] = edge & mask;
            }
        }
        let s0 = en_src as usize;
        if !wide {
            let shifted = code << bits;
            for d in 0..w as usize {
                rep.edges[s0 + d] = shifted | (dst + d as u32);
            }
        } else {
            for d in 0..w as usize {
                rep.edges[s0 + d] = dst + d as u32;
                rep.extra[s0 + d] = code;
            }
        }
        en_src += w;
        en_rem -= w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(en_rem, 0);
    debug_assert_eq!(en_idx, entries.len());

    let t_mat1 = Instant::now();
    stats.mat_ns = t_mat1.duration_since(t_elim1).as_nanos() as u64;
    stats.surviving_nodes = surviving;
    stats.wide_edges = wide;
}

/// Engine 2 entry point: Zero-`K->K`-node Auxiliary Bucket Endpoint Induction.
pub fn construct_bkt_aux(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    num_scale: u64,
    denom_scale: u64,
    sc: &mut AnytimeScratch,
    rep: &mut AnytimeMap,
) -> Result<AnytimeStats, &'static str> {
    if n == 0 || n > MAX_BLOCK_N || (orig_ptr as usize) >= n {
        return Err("invalid block parameters");
    }
    let t0 = Instant::now();
    pass1_bucket_census(records, n, sc)?;
    let (is_elim, _) =
        select_buckets_by_leverage(&sc.counts, &sc.r_f, &sc.r_l, num_scale, denom_scale);
    let t1 = Instant::now();

    let mut stats = AnytimeStats {
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        ..Default::default()
    };

    // Upper bound on auxiliary nodes: sum_{c in E} (r_F[c] + r_L[c]) + 260
    let mut est_nodes: usize = 264;
    for (c, &elim) in is_elim.iter().enumerate() {
        if elim {
            est_nodes += (sc.r_f[c] + sc.r_l[c]) as usize;
        }
    }
    let use_narrow = est_nodes < NARROW_NODES;
    if use_narrow {
        run_bkt_aux_with::<NarrowNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            &sc.counts,
            &is_elim,
            n as u32,
            orig_ptr,
            &mut sc.narrow,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            &mut sc.entries,
            &mut sc.exits,
            rep,
            &mut stats,
        );
    } else {
        run_bkt_aux_with::<WideNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            &sc.counts,
            &is_elim,
            n as u32,
            orig_ptr,
            &mut sc.wide,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            &mut sc.entries,
            &mut sc.exits,
            rep,
            &mut stats,
        );
    }

    stats.total_ns = Instant::now().duration_since(t0).as_nanos() as u64;
    stats.peak_scratch_bytes = sc.peak_bytes(use_narrow);
    Ok(stats)
}

/// Engine 3: Hybrid Thick-Strip (`w > limit`) + High-Leverage Bucket (`is_elim[c]`)
/// using OpenCore's exact auxiliary exchange!
///
/// Any maximal run `(c, pos, width)` is eliminated iff `is_elim[c] || width > limit`
/// (with `orig_ptr` always kept thin, identical to `OpenCore::Pass::take`).
/// - When `is_elim = [false; 256]` and `limit = 16`: exact `OpenCells` (`ctrl_open_fwd_4lane`).
/// - When `is_elim` selects high-leverage buckets and `limit = 16` or `32`: eliminates entire
///   high-leverage F-buckets WITHOUT `OutQ16` pushes PLUS thick runs inside kept buckets!
#[allow(clippy::too_many_arguments)]
pub fn construct_hybrid_open_bkt(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    limit: u32,
    num_scale: u64,
    denom_scale: u64,
    sc: &mut AnytimeScratch,
    open: &mut crate::open_core::OpenCore,
    out_buf: &mut Vec<u8>,
) -> Result<(AnytimeStats, usize, u32, u32), &'static str> {
    if n == 0 || n > MAX_BLOCK_N || (orig_ptr as usize) >= n {
        return Err("invalid block parameters");
    }
    let t0 = Instant::now();
    pass1_bucket_census(records, n, sc)?;
    let (is_elim, elim_bkts) =
        select_buckets_by_leverage(&sc.counts, &sc.r_f, &sc.r_l, num_scale, denom_scale);
    let mut lim_of = [limit; 256];
    for c in 0..256 {
        if is_elim[c] {
            lim_of[c] = 0;
        }
    }
    let t1 = Instant::now();

    out_buf.resize(n + INLINE, 0);
    let (a6a_ns, a6b_ns, f, heads, cursors, ns) = open.run_a6a_per_byte_limit_a6b(
        &sc.run_pos,
        &sc.run_byte,
        n as u32,
        orig_ptr,
        &lim_of,
        &mut out_buf[..],
    );
    let t_w0 = Instant::now();
    let m = f.m as usize;
    let (bits, wide) = open.wire_forward_outq(m, &heads, &cursors, &out_buf[..]);
    let t_w1 = Instant::now();

    let stats = AnytimeStats {
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        build_ns: a6a_ns,
        elim_ns: a6b_ns,
        mat_ns: t_w1.duration_since(t_w0).as_nanos() as u64,
        total_ns: t_w1.duration_since(t0).as_nanos() as u64,
        initial_nodes: ns as u64,
        steps: 0,
        spirals: 0,
        rules: 0,
        surviving_nodes: open.bands.len() as u64,
        kk_runs: 0,
        kk_rows: 0,
        elim_rows: u64::from(n as u32 - f.m),
        kept_rows: u64::from(f.m),
        elim_buckets: elim_bkts,
        peak_scratch_bytes: sc.run_pos.len() * 4 + sc.run_byte.len() + open.scratch_bytes(),
        wide_edges: wide,
    };
    Ok((stats, m, f.mark, bits))
}

/// Exact O(r) discovery of the largest 1-gram F-bucket `[l1, r1)` (zero 2-gram/3-gram scan).
pub fn discover_top_1gram(counts: &[u32; 256], starts: &[u32; 256]) -> (u32, u32) {
    let mut best_c = 0usize;
    let mut best_w = 0u32;
    for (c, &cnt) in counts.iter().enumerate() {
        if cnt > best_w {
            best_w = cnt;
            best_c = c;
        }
    }
    (starts[best_c], starts[best_c] + best_w)
}

/// Exact O(r) discovery of the largest 2-gram F-interval `[l2, r2)` directly from maximal L-runs
/// (no dense FL, no 3-gram scan: counts pairs `(c_f, c_l)` where run of byte `c_l` lands inside
/// F-bucket `c_f`, i.e., F-rows in `F(c_f)` whose L-byte is `c_l` -> backward-LF image of
/// `F(c_f)` inside `F(c_l)` is the 2-gram `c_l c_f`!).
pub fn discover_top_2gram(
    run_pos: &[u32],
    run_byte: &[u8],
    counts: &[u32; 256],
    starts: &[u32; 256],
    n: u32,
) -> (u32, u32) {
    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    // For each F-bucket `c` (byte of L-run), the runs of `c` sweep F(c) = [starts[c], bkt_end[c])
    // in L-order. Every consecutive group of runs of `c` whose L-positions fall inside the SAME
    // F-bucket `u_bkt` forms the exact 2-gram F-interval for `(c, u_bkt)`!
    let mut best_l = 0u32;
    let mut best_w = 0u32;
    let mut cur_f = *starts;
    let mut seg_bkt = [u16::MAX; 256];
    let mut seg_start = [0u32; 256];
    let mut seg_len = [0u32; 256];
    let mut u_bkt = 0usize;
    let r = run_byte.len();
    for j in 0..r {
        let mut u = run_pos[j];
        let u_end = run_pos[j + 1];
        let c = usize::from(run_byte[j]);
        while u < u_end {
            while u_bkt < 255 && u >= bkt_end[u_bkt] {
                u_bkt += 1;
            }
            let take = (u_end - u).min(bkt_end[u_bkt] - u);
            let t = cur_f[c];
            cur_f[c] = t + take;
            let ub = u_bkt as u16;
            if seg_bkt[c] == ub {
                seg_len[c] += take;
            } else {
                if seg_len[c] > best_w {
                    best_w = seg_len[c];
                    best_l = seg_start[c];
                }
                seg_bkt[c] = ub;
                seg_start[c] = t;
                seg_len[c] = take;
            }
            u += take;
        }
    }
    for c in 0..256 {
        if seg_len[c] > best_w {
            best_w = seg_len[c];
            best_l = seg_start[c];
        }
    }
    let _ = counts;
    (best_l, best_l + best_w)
}

/// Synchronized-interval endpoint induction for ANY contiguous F-interval `[la, ra) U {orig_ptr}`
/// (e.g., top-1-gram, top-2-gram, or top-3-gram), with optional anytime suffix stopping:
///   - Coordinates `[0, m_anchor)` = `[la, ra) U {orig_ptr}` (always kept, synchronized!)
///   - Coordinates `[m_anchor, m_thin)` = remaining thin runs (`w <= thick_limit`) outside anchor
///   - Coordinates `[m_thin, n)` = remaining thick runs (`w > thick_limit`) outside anchor (eliminated FIRST!)
///
/// When `max_steps == u64::MAX`, eliminates all `n - m_anchor` non-anchor rows
/// (exact full first-return map on `[la, ra) U {orig_ptr}`).
/// When `max_steps` stops early, returns an exact, zero-fallback consumable map on `[0, m_t)`.
#[allow(clippy::too_many_arguments)]
fn run_sync_interval_with<N: NodeLinks>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    orig_ptr: u32,
    la: u32,
    ra: u32,
    max_elim_rows: u32,
    max_steps: u64,
    nodes: &mut Vec<N>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut Vec<u32>,
    contents: &mut Vec<u32>,
    rep: &mut AnytimeMap,
    stats: &mut AnytimeStats,
) {
    let t_bld0 = Instant::now();
    let r = run_byte.len();
    let orig_outside = orig_ptr < la || orig_ptr >= ra;
    let is_anchor = |x: u32| (x >= la && x < ra) || (orig_outside && x == orig_ptr);

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(la);
    push_cut(ra);
    if orig_outside {
        push_cut(orig_ptr);
        push_cut(orig_ptr + 1);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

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

        if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
            emit_direct(nodes, w, lit, ci, is_anchor(t), is_anchor(u));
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
                emit_direct(nodes, w, lit, ci, is_anchor(t), is_anchor(u));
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
                    emit_direct(nodes, sw, lit, ci, is_anchor(st), is_anchor(su));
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

    let mut prev0 = 0u32;
    for &(head, tail) in f_a.iter().chain(f_b.iter()) {
        if tail == 0 {
            continue;
        }
        nodes[prev0 as usize].set_next0(head);
        nodes[head as usize].set_prev0(prev0);
        prev0 = tail;
    }
    nodes[prev0 as usize].set_next0(0);
    nodes[0].set_prev0(prev0);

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

    stats.initial_nodes = (nodes.len() - 1) as u64;
    short_rules.clear();
    long_rules.clear();
    let t_bld1 = Instant::now();
    stats.build_ns = t_bld1.duration_since(t_bld0).as_nanos() as u64;

    let (eliminated, steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_anytime::<N, true>(nodes, short_rules, long_rules, max_elim_rows, max_steps)
    } else {
        eliminate_anytime::<N, false>(nodes, short_rules, long_rules, max_elim_rows, max_steps)
    };
    let t_elim1 = Instant::now();
    stats.elim_ns = t_elim1.duration_since(t_bld1).as_nanos() as u64;
    stats.steps = steps;
    stats.spirals = spirals;
    stats.rules = (short_rules.len() + long_rules.len()) as u64;
    stats.elim_rows = u64::from(eliminated);

    let m = (n - eliminated) as usize;
    stats.kept_rows = m as u64;
    assign_bottom_dense(nodes, m as u32);

    // Exact mark coordinate in conjugated anchor prefix [0, m_anchor):
    let mark = if orig_outside {
        if orig_ptr < la {
            0
        } else {
            ra - la
        }
    } else {
        orig_ptr - la
    };
    let bits = (32 - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
    let code_cap = if bits < 31 { 1u32 << (31 - bits) } else { 0 };
    rep.n = n as usize;
    rep.m = m;
    rep.mark = mark;
    rep.bits = bits;
    rep.reset_words();
    rep.edges.resize(m, 0);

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

    let mut wide = false;
    let mut surviving = 0u64;
    let mut k = 0usize;
    let mut id = nodes[0].next0();
    while id != 0 {
        surviving += 1;
        let w = nodes[id as usize].width() as usize;
        let dst = nodes[id as usize].bottom();
        let handle = nodes[id as usize].word();
        let code = intern_anytime(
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
            rep.extra.resize(m, 0);
            let mask = (1u32 << bits) - 1;
            for i in 0..k {
                let edge = rep.edges[i];
                rep.extra[i] = edge >> bits;
                rep.edges[i] = edge & mask;
            }
        }
        if !wide {
            let shifted = code << bits;
            for d in 0..w {
                rep.edges[k + d] = shifted | (dst + d as u32);
            }
        } else {
            for d in 0..w {
                rep.edges[k + d] = dst + d as u32;
                rep.extra[k + d] = code;
            }
        }
        k += w;
        id = nodes[id as usize].next0();
    }
    debug_assert_eq!(k, m);
    let t_mat1 = Instant::now();
    stats.mat_ns = t_mat1.duration_since(t_elim1).as_nanos() as u64;
    stats.surviving_nodes = surviving;
    stats.wide_edges = wide;
}

/// Synchronized k-gram (k=1 or k=2) endpoint induction (exact full contraction or anytime step stop).
pub fn construct_sync_kgram(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    k_gram: u8,
    max_steps: u64,
    sc: &mut AnytimeScratch,
    rep: &mut AnytimeMap,
) -> Result<AnytimeStats, &'static str> {
    if n == 0 || n > MAX_BLOCK_N || (orig_ptr as usize) >= n {
        return Err("invalid block parameters");
    }
    let t0 = Instant::now();
    // Lightweight Pass 1: maximal runs + counts + starts (no r_L scan needed for 1-gram!)
    sc.run_pos.clear();
    sc.run_byte.clear();
    sc.counts = [0u32; 256];
    maximal(records, |c, pos, w| {
        sc.run_pos.push(pos);
        sc.run_byte.push(c);
        sc.counts[usize::from(c)] += w;
    });
    sc.run_pos.push(n as u32);
    let mut sum = 0u32;
    for c in 0..256 {
        sc.starts[c] = sum;
        sum += sc.counts[c];
    }
    if sum as usize != n {
        return Err("record sum mismatch");
    }
    let n32 = n as u32;
    let (la, ra) = if k_gram == 1 {
        discover_top_1gram(&sc.counts, &sc.starts)
    } else {
        discover_top_2gram(&sc.run_pos, &sc.run_byte, &sc.counts, &sc.starts, n32)
    };
    let orig_outside = orig_ptr < la || orig_ptr >= ra;
    let m_anchor = (ra - la) + u32::from(orig_outside);
    let max_elim = n32 - m_anchor;
    let t1 = Instant::now();

    let mut stats = AnytimeStats {
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        ..Default::default()
    };
    let r = sc.run_byte.len();
    let use_narrow = r + 16 < NARROW_NODES;
    if use_narrow {
        run_sync_interval_with::<NarrowNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            n32,
            orig_ptr,
            la,
            ra,
            max_elim,
            max_steps,
            &mut sc.narrow,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            rep,
            &mut stats,
        );
    } else {
        run_sync_interval_with::<WideNode>(
            &sc.run_pos,
            &sc.run_byte,
            &sc.starts,
            n32,
            orig_ptr,
            la,
            ra,
            max_elim,
            max_steps,
            &mut sc.wide,
            &mut sc.short_rules,
            &mut sc.long_rules,
            &mut sc.memo,
            &mut sc.stack,
            &mut sc.tmp_word,
            &mut sc.rel_memos,
            &mut sc.pairs,
            &mut sc.contents,
            rep,
            &mut stats,
        );
    }
    stats.total_ns = Instant::now().duration_since(t0).as_nanos() as u64;
    stats.peak_scratch_bytes = sc.peak_bytes(use_narrow);
    Ok(stats)
}

/// Candidate width ladder for Pass-1 2-regime cost-model stopping.
pub const WIDTH_LADDER: [u32; 7] = [128, 64, 32, 24, 16, 12, 8];

/// Cheap deterministic Pass-1-only 2-regime cost selector (calibrated strictly on train
/// `wikidata[0..117]`, frozen in `protocol.md` commit `d1243dfe`):
///   - `alpha = 290.0` ns per eliminated strip (`w > L`)
///   - `beta  = 6.0` ns per kept row when `4 * m(L) <= 262_144` (L2-resident `edges`)
///   - `beta  = 12.0` ns per kept row when `4 * m(L) > 262_144` (L3-resident `edges`)
///
/// Returns `(chosen_limit, m_est, ns_est)`. Uses zero future timing and zero oracle.
pub fn select_limit_pass1(records: &[u16]) -> (u32, u32, u32) {
    let mut ns_at = [0u32; 7];
    let mut m_at = [0u32; 7];
    maximal(records, |_c, _pos, w| {
        for (i, &lim) in WIDTH_LADDER.iter().enumerate() {
            if w > lim {
                ns_at[i] += 1;
            } else {
                m_at[i] += w;
            }
        }
    });
    const ALPHA: f64 = 290.0;
    const BETA_L2: f64 = 6.0;
    const BETA_L3: f64 = 12.0;
    let mut best_i = 0usize;
    let mut best_cost = f64::INFINITY;
    for i in 0..WIDTH_LADDER.len() {
        let beta = if (m_at[i] as usize) * 4 <= 262_144 {
            BETA_L2
        } else {
            BETA_L3
        };
        let cost = ALPHA * f64::from(ns_at[i]) + beta * f64::from(m_at[i]);
        if cost < best_cost {
            best_cost = cost;
            best_i = i;
        }
    }
    (WIDTH_LADDER[best_i], m_at[best_i], ns_at[best_i])
}

/// Runs cheap Pass-1 2-regime cost selector and executes `OpenCore` at the chosen `L*`,
/// charging the full Pass-1 selector time inside construction `C`.
pub fn construct_open_pass1_stop(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    open: &mut crate::open_core::OpenCore,
    out_buf: &mut Vec<u8>,
) -> Result<(AnytimeStats, usize, u32, u32, u32), &'static str> {
    if n == 0 || n > MAX_BLOCK_N || (orig_ptr as usize) >= n {
        return Err("invalid block parameters");
    }
    let t0 = Instant::now();
    let (lim, _m_est, ns_est) = select_limit_pass1(records);
    let t1 = Instant::now();
    let (a6a_ns, a6b_ns, f, heads, cursors) =
        open.run_a6a_a6b_outq(records, n as u32, orig_ptr, lim, out_buf);
    let t_w0 = Instant::now();
    let m = f.m as usize;
    let (bits, wide) = open.wire_forward_outq(m, &heads, &cursors, &out_buf[..]);
    let t_w1 = Instant::now();
    let stats = AnytimeStats {
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        build_ns: a6a_ns,
        elim_ns: a6b_ns,
        mat_ns: t_w1.duration_since(t_w0).as_nanos() as u64,
        total_ns: t_w1.duration_since(t0).as_nanos() as u64,
        initial_nodes: u64::from(ns_est),
        steps: 0,
        spirals: 0,
        rules: 0,
        surviving_nodes: open.bands.len() as u64,
        kk_runs: 0,
        kk_rows: 0,
        elim_rows: u64::from(n as u32 - f.m),
        kept_rows: u64::from(f.m),
        elim_buckets: lim,
        peak_scratch_bytes: open.scratch_bytes(),
        wide_edges: wide,
    };
    Ok((stats, m, f.mark, bits, lim))
}

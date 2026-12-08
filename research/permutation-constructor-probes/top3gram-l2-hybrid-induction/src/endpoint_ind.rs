#![allow(dead_code, clippy::all)]
//! Direct conjugated labelled endpoint interval-exchange induction for `top_3gram_flat_c32_1lane`.
//!
//! Standalone `#![forbid(unsafe_code)]` module under `research/permutation-constructor-probes/top3gram-flat-c32/`.
//! Implements `v4a_endpoint_direct` (protocol-v4-induction.md).

use crate::constructors::{
    discover_top_3gram_from_runs, passes_density_guard, AnchorGeom, ConstructScratch,
    ConstructStats, FlatSpanMap, PhaseTimings, INLINE32,
};
use std::time::Instant;

const NARROW_NODES: usize = 1 << 16;
const RULE: usize = 4;
const INLINE_BYTES: usize = 15;
// 26-bit rule id -> up to 67,108,863 rules; 6-bit saturated length (max 63 > INLINE_BYTES=15).
const ID_BITS: u32 = 26;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
// Max rules created by a single spiral contraction (q < 2^20 -> 2*20 + 1).
const SPIRAL_RULES: usize = 2 * 20 + 1;

const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

/// A node's circular doubly-linked list links inside the `u32` arena.
trait Links {
    const STRIDE: usize;
    const BOTTOM: usize;
    fn prev(a: &[u32], id: u32, side: usize) -> u32;
    fn next(a: &[u32], id: u32, side: usize) -> u32;
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
}

struct Narrow;
struct Wide;

impl Links for Narrow {
    const STRIDE: usize = 4;
    const BOTTOM: usize = 1;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] >> 16
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
}

impl Links for Wide {
    const STRIDE: usize = 6;
    const BOTTOM: usize = 2;
    #[inline(always)]
    fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 6 + 2 * side]
    }
    #[inline(always)]
    fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 6 + 2 * side + 1]
    }
    #[inline(always)]
    fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + 2 * side] = to;
    }
    #[inline(always)]
    fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        a[id as usize * 6 + 2 * side + 1] = to;
    }
}

#[derive(Default, Clone, Copy)]
pub struct EndpointDetail {
    pub initial_nodes: u64,
    pub steps: u64,
    pub spirals: u64,
    pub spiral_steps_saved: u64,
    pub self_cycles: u64,
    pub rules: u64,
    pub surviving_nodes: u64,
    pub arena_peak_words: usize,
    pub peak_scratch_cap_bytes: usize,
    pub elim_ns: u64,
    pub mat_ns: u64,
}

#[derive(Default)]
pub struct EndpointScratch {
    pub arena: Vec<u32>,
    pub stack: Vec<u32>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    pub last_detail: EndpointDetail,
}

struct Elim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

#[cold]
#[inline(never)]
fn grow(a: &mut Vec<u32>, need: usize) {
    a.resize(need.max(2 * a.len()), 0);
}

impl<L: Links> Elim<'_, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    #[inline(always)]
    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            L::set_next(self.a, *tail, side, id);
        }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }

    fn close_chains(&mut self, side: usize, chains: &[(u32, u32)]) {
        let mut prev = 0u32;
        for &(head, tail) in chains {
            if tail == 0 {
                continue;
            }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn insert_after(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }

    #[inline(always)]
    fn rule(&self, w: u32) -> usize {
        self.base + (w - 257) as usize * RULE
    }

    #[inline(always)]
    fn len(&self, w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = self.rule(w);
            let tag = self.a[r + 3];
            if tag >> 28 == 0 {
                tag >> 24
            } else {
                self.a[r + 2]
            }
        }
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = self.rule(id);
        u128::from(self.a[r])
            | (u128::from(self.a[r + 1]) << 32)
            | (u128::from(self.a[r + 2]) << 64)
            | (u128::from(self.a[r + 3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = ((self.top - self.base) / RULE) as u32 + 257;
        debug_assert!(id <= ID_MASK, "rule id overflow");
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left_id, right_id) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.len(left_id) + self.len(right_id)
        };
        let rule = if len <= INLINE_BYTES as u32 {
            let bytes = self.short_payload(left_id)
                | (self.short_payload(right_id) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left_id, right_id, len, u32::MAX]
        };
        self.a[self.top..self.top + RULE].copy_from_slice(&rule);
        self.top += RULE;
        (len.min(SATURATED) << ID_BITS) | id
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.join(base, base);
        }
    }

    /// Forward-oriented tail elimination: Side 0 = source (F), Side 1 = image (L).
    /// Composes `y` (entering tail of Side 1) followed by `x` (leaving tail of Side 0):
    /// `word = join(word(y), word(x))`.
    fn eliminate(
        &mut self,
        remaining: &mut u32,
        steps: &mut u64,
        spirals: &mut u64,
        spiral_saved: &mut u64,
        self_cycles: &mut u64,
    ) -> bool {
        let mut left = *remaining;
        let mut taken = *steps;
        let mut sp_cnt = *spirals;
        let mut sp_saved = *spiral_saved;
        let mut sc_cnt = *self_cycles;
        let room = SPIRAL_RULES * RULE;
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let x = L::prev(self.a, 0, 0);
            let y = L::prev(self.a, 0, 1);
            let aw = self.width(x);
            let bw = self.width(y);
            if x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    debug_assert!(q * bw < aw && q * bw <= left);
                    let tail = self.power(self.word(x), q);
                    let word = self.join(self.word(y), tail);
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += 1;
                    sp_cnt += 1;
                    sp_saved += u64::from(q - 1);
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    debug_assert!(q * aw < bw && q * aw <= left);
                    let head = self.power(self.word(y), q);
                    let word = self.join(head, self.word(x));
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    taken += 1;
                    sp_cnt += 1;
                    sp_saved += u64::from(q - 1);
                    continue;
                }
            }
            let w = aw.min(bw);
            debug_assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                sc_cnt += 1;
                continue;
            }
            let word = self.join(self.word(y), self.word(x));
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert_after(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert_after(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        };
        *remaining = left;
        *steps = taken;
        *spirals = sp_cnt;
        *spiral_saved = sp_saved;
        *self_cycles = sc_cnt;
        done
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0u32, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let w_first = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += w_first;
            if next == last {
                debug_assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        debug_assert_eq!(lo, hi);
    }

    fn append(&mut self, word_id: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word_id);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = self.rule(id);
                let tag = self.a[r + 3];
                if tag >> 28 == 0 {
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                let rule = &mut self.a[r..r + RULE];
                if tag == u32::MAX {
                    rule[3] = 0x8000_0000 | (dest.len() as u32);
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let len = rule[2] as usize;
                    dest.extend_from_within(start..start + len);
                }
            }
        }
    }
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

#[inline(always)]
fn intern_word<L: Links>(
    e: &mut Elim<L>,
    handle: u32,
    pairs: &mut [u32],
    contents: &mut [u32],
    stack: &mut Vec<u32>,
    rep: &mut FlatSpanMap,
) -> u32 {
    let id = handle & ID_MASK;
    let pslot = 2 * ((id.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == id {
        return pairs[pslot + 1];
    }

    let hlen = (handle >> ID_BITS) as usize;
    let code = if hlen <= INLINE_BYTES {
        let buf = e.short_payload(id).to_le_bytes();
        let bytes = &buf[..hlen];
        let cslot = hash_bytes(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let found = if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == hlen && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            prev - 1
        } else {
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let c = rep.spans.len() as u32;
            rep.spans.push(((hlen as u64) << 32) | u64::from(start));
            contents[cslot] = c + 1;
            c
        }
    } else {
        // Long DAG rule (id >= 257)
        let r = e.rule(id);
        let tag = e.a[r + 3];
        let (start, len) = if tag != u32::MAX {
            ((tag & 0x7fff_ffff) as usize, e.a[r + 2] as usize)
        } else {
            let start = rep.spelling.len();
            e.append(id, stack, &mut rep.spelling);
            (start, rep.spelling.len() - start)
        };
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
            rep.spans.push(((len as u64) << 32) | (start as u64));
            contents[cslot] = c + 1;
            c
        }
    };

    pairs[pslot] = id;
    pairs[pslot + 1] = code;
    code
}

#[allow(clippy::too_many_arguments)]
fn run_endpoint_with<L: Links>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    ep: &mut EndpointScratch,
    rep: &mut FlatSpanMap,
    table_ns: &mut u64,
    prop_ns: &mut u64,
) -> EndpointDetail {
    let t_tbl0 = Instant::now();
    let r = run_byte.len();

    // Collect sorted, deduplicated interior boundary cut points of A = [l3, r3) U {orig_ptr}
    let mut cuts = [0u32; 4];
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

    let max_nodes = r + 2 * ncuts + 2;
    let init_words = L::STRIDE * max_nodes + RULE * (max_nodes * 2).max(2048);
    if ep.arena.len() < init_words {
        ep.arena.resize(init_words, 0);
    }

    let mut e = Elim::<L> {
        a: &mut ep.arena,
        base: 0,
        top: 0,
        nodes: 0,
        _links: std::marker::PhantomData,
    };
    // Sentinel node 0
    e.node(0, 0);

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    let mut l_a = (0u32, 0u32);
    let mut l_b = (0u32, 0u32);
    let mut cur_f = *starts;

    for j in 0..r {
        let u = run_pos[j];
        let w = run_pos[j + 1] - u;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t = cur_f[ci];
        cur_f[ci] = t + w;
        let lit = literal(c);

        // Fast check: does any interior cut fall strictly inside (t, t+w) or (u, u+w)?
        let mut has_cut = false;
        for &p in &cuts[..ncuts] {
            if (p > t && p < t + w) || (p > u && p < u + w) {
                has_cut = true;
                break;
            }
        }
        if !has_cut {
            let id = e.node(w, lit);
            if geom.is_anchor(t) {
                e.append_to(&mut f_a[ci], id, 0);
            } else {
                e.append_to(&mut f_b[ci], id, 0);
            }
            if geom.is_anchor(u) {
                e.append_to(&mut l_a, id, 1);
            } else {
                e.append_to(&mut l_b, id, 1);
            }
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
                if p > u && p < u + w {
                    offs[noffs] = p - u;
                    noffs += 1;
                }
            }
            offs[..noffs].sort_unstable();
            let mut prev_o = 0u32;
            for &o in &offs[1..noffs] {
                if o == prev_o {
                    continue;
                }
                let sw = o - prev_o;
                let st = t + prev_o;
                let su = u + prev_o;
                let id = e.node(sw, lit);
                if geom.is_anchor(st) {
                    e.append_to(&mut f_a[ci], id, 0);
                } else {
                    e.append_to(&mut f_b[ci], id, 0);
                }
                if geom.is_anchor(su) {
                    e.append_to(&mut l_a, id, 1);
                } else {
                    e.append_to(&mut l_b, id, 1);
                }
                prev_o = o;
            }
        }
    }

    // Link Side 0: all f_a[0..256] then all f_b[0..256]
    let mut prev0 = 0u32;
    for &(head, tail) in &f_a {
        if tail == 0 {
            continue;
        }
        L::set_next(e.a, prev0, 0, head);
        L::set_prev(e.a, head, 0, prev0);
        prev0 = tail;
    }
    for &(head, tail) in &f_b {
        if tail == 0 {
            continue;
        }
        L::set_next(e.a, prev0, 0, head);
        L::set_prev(e.a, head, 0, prev0);
        prev0 = tail;
    }
    L::set_next(e.a, prev0, 0, 0);
    L::set_prev(e.a, 0, 0, prev0);

    // Link Side 1: l_a then l_b
    e.close_chains(1, &[l_a, l_b]);

    let initial_nodes = u64::from(e.nodes - 1);
    e.base = L::STRIDE * e.nodes as usize;
    e.top = e.base;

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let mut remaining = n - geom.m as u32;
    let mut steps = 0u64;
    let mut spirals = 0u64;
    let mut spiral_saved = 0u64;
    let mut self_cycles = 0u64;

    while !e.eliminate(
        &mut remaining,
        &mut steps,
        &mut spirals,
        &mut spiral_saved,
        &mut self_cycles,
    ) {
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        grow(&mut ep.arena, top + SPIRAL_RULES * RULE);
        e = Elim::<L> {
            a: &mut ep.arena,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
    }

    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules = ((e.top - e.base) / RULE) as u64;
    let arena_peak_words = e.top;

    // Assign compact [0, m) image coordinates on Side 1
    e.assign_bottom(geom.m as u32);

    // Materialize FlatSpanMap directly by walking Side 0
    rep.n = n as usize;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    if ep.pairs.len() < 2 * PAIR_SLOTS {
        ep.pairs.resize(2 * PAIR_SLOTS, 0);
    } else {
        ep.pairs[..2 * PAIR_SLOTS].fill(0);
    }
    if ep.contents.len() < CONTENT_SLOTS {
        ep.contents.resize(CONTENT_SLOTS, 0);
    } else {
        ep.contents[..CONTENT_SLOTS].fill(0);
    }

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = L::next(e.a, 0, 0);
    while id != 0 {
        surviving_nodes += 1;
        let w = e.width(id) as usize;
        let dst = e.bottom(id);
        let handle = e.word(id);
        let code = intern_word(
            &mut e,
            handle,
            &mut ep.pairs[..2 * PAIR_SLOTS],
            &mut ep.contents[..CONTENT_SLOTS],
            &mut ep.stack,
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
        id = L::next(e.a, id, 0);
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    *prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let peak_scratch_cap_bytes = ep.arena.capacity() * 4
        + ep.stack.capacity() * 4
        + ep.pairs.capacity() * 4
        + ep.contents.capacity() * 4;

    EndpointDetail {
        initial_nodes,
        steps,
        spirals,
        spiral_steps_saved: spiral_saved,
        self_cycles,
        rules,
        surviving_nodes,
        arena_peak_words,
        peak_scratch_cap_bytes,
        elim_ns,
        mat_ns,
    }
}

/// Untimed structural diagnostic: measures step/word histograms and compares alternative
/// suffix conjugation orders (asc, rot, bkt_wide_tail, bkt_thin_tail) on one block.
pub fn diagnose_block_orders(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    scratch: &mut ConstructScratch,
) -> [(u64, u64, u64, u64, u64, u64); 4] {
    let disc = discover_top_3gram_from_runs(records, n, orig_ptr, scratch).expect("disc");
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let r = disc.r;
    let n32 = n as u32;

    // Mode 0: asc ([0,l3) ++ [r3,n)), Mode 1: rot ([r3,n) ++ [0,l3))
    // Mode 2: F-buckets sorted so widest avg-run-width buckets are at tail (eliminated first)
    // Mode 3: F-buckets sorted so thinnest avg-run-width buckets are at tail (eliminated first)
    let mut results = [(0u64, 0u64, 0u64, 0u64, 0u64, 0u64); 4];

    // Precompute avg run width per F-bucket
    let mut bkt_rows = [0u64; 256];
    let mut bkt_runs = [0u64; 256];
    for j in 0..r {
        let c = usize::from(scratch.run_byte[j]);
        bkt_rows[c] += u64::from(scratch.run_pos[j + 1] - scratch.run_pos[j]);
        bkt_runs[c] += 1;
    }
    let mut bkt_order_wide_tail: Vec<usize> = (0..256).collect();
    bkt_order_wide_tail.sort_by(|&a, &b| {
        // Ascending avg width -> widest buckets at the tail!
        let lhs = bkt_rows[a] * bkt_runs[b].max(1);
        let rhs = bkt_rows[b] * bkt_runs[a].max(1);
        lhs.cmp(&rhs).then(a.cmp(&b))
    });
    let mut bkt_order_thin_tail = bkt_order_wide_tail.clone();
    bkt_order_thin_tail.reverse();

    let mut bkt_rank_wide = [0usize; 256];
    let mut bkt_rank_thin = [0usize; 256];
    for (pos, &c) in bkt_order_wide_tail.iter().enumerate() {
        bkt_rank_wide[c] = pos;
    }
    for (pos, &c) in bkt_order_thin_tail.iter().enumerate() {
        bkt_rank_thin[c] = pos;
    }

    for (mode, slot) in results.iter_mut().enumerate() {
        // Build cuts
        let mut cuts: Vec<u32> = Vec::new();
        let mut add_cut = |x: u32| {
            if x > 0 && x < n32 {
                cuts.push(x);
            }
        };
        add_cut(geom.l3);
        add_cut(geom.r3);
        if geom.orig_outside {
            add_cut(geom.orig_ptr);
            add_cut(geom.orig_ptr + 1);
        }
        if mode >= 2 {
            for &s in &disc.starts {
                add_cut(s);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();

        // Collect pieces (src_lo, img_lo, width, byte)
        let mut pieces: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(r + cuts.len() * 2 + 8);
        let mut cur_f = disc.starts;
        for j in 0..r {
            let u = scratch.run_pos[j];
            let w = scratch.run_pos[j + 1] - u;
            let c = scratch.run_byte[j];
            let t = cur_f[usize::from(c)];
            cur_f[usize::from(c)] = t + w;

            let mut offs = Vec::new();
            offs.push(0u32);
            offs.push(w);
            // Binary search cuts in (t, t+w) and (u, u+w)
            let it = cuts.partition_point(|&p| p <= t);
            for &p in &cuts[it..] {
                if p >= t + w {
                    break;
                }
                offs.push(p - t);
            }
            let iu = cuts.partition_point(|&p| p <= u);
            for &p in &cuts[iu..] {
                if p >= u + w {
                    break;
                }
                offs.push(p - u);
            }
            offs.sort_unstable();
            offs.dedup();
            for pair in offs.windows(2) {
                let o0 = pair[0];
                let o1 = pair[1];
                pieces.push((t + o0, u + o0, o1 - o0, c));
            }
        }

        let bkt_of = |x: u32| -> usize {
            // Largest c with starts[c] <= x (and counts > 0)
            disc.starts.partition_point(|&s| s <= x).saturating_sub(1)
        };
        let key_of = |x: u32| -> (u8, usize, u32) {
            if geom.is_anchor(x) {
                (0, 0, x)
            } else {
                match mode {
                    0 => (1, 0, x),
                    1 => (1, if x >= geom.r3 { 0 } else { 1 }, x),
                    2 => (1, bkt_rank_wide[bkt_of(x)], x),
                    _ => (1, bkt_rank_thin[bkt_of(x)], x),
                }
            }
        };

        let nn = pieces.len();
        let mut ord0: Vec<usize> = (0..nn).collect();
        ord0.sort_unstable_by_key(|&i| key_of(pieces[i].0));
        let mut ord1: Vec<usize> = (0..nn).collect();
        ord1.sort_unstable_by_key(|&i| key_of(pieces[i].1));

        let mut prev0 = vec![0u32; nn + 1];
        let mut next0 = vec![0u32; nn + 1];
        let mut prev1 = vec![0u32; nn + 1];
        let mut next1 = vec![0u32; nn + 1];
        let mut width = vec![0u32; nn + 1];
        let mut wlen = vec![1u32; nn + 1];
        for (idx, p) in pieces.iter().enumerate() {
            width[idx + 1] = p.2;
        }
        let mut p = 0u32;
        for &i in &ord0 {
            let id = (i + 1) as u32;
            next0[p as usize] = id;
            prev0[id as usize] = p;
            p = id;
        }
        next0[p as usize] = 0;
        prev0[0] = p;

        p = 0;
        for &i in &ord1 {
            let id = (i + 1) as u32;
            next1[p as usize] = id;
            prev1[id as usize] = p;
            p = id;
        }
        next1[p as usize] = 0;
        prev1[0] = p;

        let mut left = n32 - geom.m as u32;
        let mut steps = 0u64;
        let mut w1 = 0u64;
        let mut l3 = 0u64;
        let mut l7 = 0u64;
        let mut l15 = 0u64;
        let mut lbig = 0u64;

        while left > 0 {
            let x = prev0[0] as usize;
            let y = prev1[0] as usize;
            let aw = width[x];
            let bw = width[y];
            let w = aw.min(bw);
            left -= w;
            steps += 1;
            if w == 1 {
                w1 += 1;
            }
            if x == y {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let py1 = prev1[y];
                next1[py1 as usize] = 0;
                prev1[0] = py1;
                continue;
            }
            let nl = wlen[y] + wlen[x];
            if nl <= 3 {
                l3 += 1;
            } else if nl <= 7 {
                l7 += 1;
            } else if nl <= 15 {
                l15 += 1;
            } else {
                lbig += 1;
            }
            if aw <= bw {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let ny0 = next0[y];
                prev0[x] = y as u32;
                next0[x] = ny0;
                next0[y] = x as u32;
                prev0[ny0 as usize] = x as u32;
                wlen[x] = nl;
                if aw == bw {
                    let py0 = prev0[y];
                    let ny0b = next0[y];
                    next0[py0 as usize] = ny0b;
                    prev0[ny0b as usize] = py0;
                    let py1 = prev1[y];
                    next1[py1 as usize] = 0;
                    prev1[0] = py1;
                } else {
                    width[y] = bw - w;
                }
            } else {
                let py1 = prev1[y];
                next1[py1 as usize] = 0;
                prev1[0] = py1;
                let nx1 = next1[x];
                prev1[y] = x as u32;
                next1[y] = nx1;
                next1[x] = y as u32;
                prev1[nx1 as usize] = y as u32;
                wlen[y] = nl;
                width[x] = aw - w;
            }
        }
        *slot = (steps, w1, l3, l7, l15, lbig);
    }
    results
}

/// `v4a_endpoint_direct`: shared Phase-1 O(r) discovery + direct conjugated labelled endpoint
/// interval-exchange induction over the r maximal L-runs.
pub fn construct_v4a_endpoint_direct(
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
    let disc = discover_top_3gram_from_runs(records, n, orig_ptr, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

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
    let detail = if max_nodes <= NARROW_NODES {
        run_endpoint_with::<Narrow>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut scratch.ep,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        )
    } else {
        run_endpoint_with::<Wide>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            &mut scratch.ep,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        )
    };
    scratch.ep.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    // Length-based peak scratch comparable to v2: phase1 buffers + used arena words + caches + stack
    let len_scratch = detail.arena_peak_words * 4
        + scratch.ep.stack.len() * 4
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = scratch.phase1_bytes_pub().max(len_scratch);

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

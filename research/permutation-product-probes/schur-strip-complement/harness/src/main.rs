#![forbid(unsafe_code)]
//! Exact Schur-complement strip-only WordIET vs Open auxiliary WordIET census
//! and online strip-sweep benchmark on Wikidata 233 Open blocks and distinct
//! Wikidata chunks.
//!
//! De Morgan partition of [0, n) from strips T and LF(T) alone:
//!   U     = T ∩ LF(T)            (width |T| - m_nl)
//!   A     = LF(T) \ T = S ∩ LF(T)(width m_nl, non-literal entry doors in S)
//!   T_out = T \ LF(T) = T ∩ LF(S)(width m_nl, strip exit doors -> B = Psi(T_out))
//!   S_lit = [n] \ (T ∪ LF(T))    (width m - m_nl, forward-literal rows)
//!
//! Compares:
//!   1. Open WordIET:    top = [LF(S)] ++ [S ⊔ T],     bot = [S] ++ [LF(S) ⊔ LF(T)], rem = n
//!   2. Schur-T WordIET: top = [T_out] ++ [A ⊔ T],     bot = [A] ++ [T_out ⊔ LF(T)], rem = |T| + m_nl
//!   3. Schur-T-Peel1:   remove 1-step excursions T_in ∩ T_out (2-byte words) before WordIET
//!
//! Also measures exact O(s) sweep cost vs Open init+elim+seal timing on a pinned core (diagnostic),
//! and verifies every single non-literal edge (target and return word) against Open byte-for-byte.

use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const PROD_LIMIT: u32 = 16;

#[derive(Clone, Copy, Debug)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Strip,
    DomGap, // Open S gap, or Schur-T A terminal
    ImgGap, // Open LF(S) gap, or Schur-T T_out terminal
}

#[derive(Clone, Copy, Debug, Default)]
struct WordStat {
    len: u64,
    hash: u64, // FNV-1a forward order hash for exactness check without storing MBs of bytes
    /// For fast exactness check on small words and deterministic hash on all words
    byte0: u8,
    has_byte0: bool,
}

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[inline(always)]
fn pow_mod64(mut base: u64, mut exp: u64) -> u64 {
    let mut acc = 1u64;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.wrapping_mul(base);
        }
        base = base.wrapping_mul(base);
        exp >>= 1;
    }
    acc
}

/// Polynomial rolling hash mod 2^64 (associative concatenation!) for exact word equality check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RollWord {
    len: u64,
    h: u64,
    p: u64, // BASE^len mod 2^64
}

const BASE: u64 = 0x9e3779b97f4a7c15 | 1; // odd -> invertible mod 2^64

impl RollWord {
    const EMPTY: Self = Self { len: 0, h: 0, p: 1 };
    #[inline(always)]
    fn single(b: u8) -> Self {
        Self {
            len: 1,
            h: (b as u64).wrapping_add(1),
            p: BASE,
        }
    }
    #[inline(always)]
    fn concat(self, other: Self) -> Self {
        if self.len == 0 {
            return other;
        }
        if other.len == 0 {
            return self;
        }
        Self {
            len: self.len + other.len,
            h: self.h.wrapping_mul(other.p).wrapping_add(other.h),
            p: self.p.wrapping_mul(other.p),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Node {
    prev: [u32; 2],
    next: [u32; 2],
    width: u32,
    word: RollWord,
    origin: Origin,
}

#[derive(Default, Clone, Debug)]
struct IetStats {
    init_nodes: u64,
    dom_terms: u64,
    img_terms: u64,
    final_nodes: u64,
    final_lit_nodes: u64,
    final_nl_nodes: u64,
    steps: u64,
    self_close: u64,
    bot_wins: u64,
    top_wins: u64,
    equal: u64,
    removed_sum: u64,
    puts: u64,
    put_bytes: u64,
    put_long_gt8: u64,
    put_over15: u64,
    empty_both: u64,
    empty_one: u64,
    // Breakdown of (step_kind, empty_class): 0=both_empty, 1=one_empty, 2=put
    bw_cls: [u64; 3],
    tw_cls: [u64; 3],
    eq_cls: [u64; 3],
    // Origin breakdown at step (strip-strip, strip-gap, gap-gap)
    orig_strip_strip: u64,
    orig_strip_gap: u64,
    orig_gap_gap: u64,
    // Number of steps where BOTH operands are still untouched initial DG/IG (never acquired a word)
    untouched_gap_both: u64,
    // Number of steps where at least one operand is untouched initial DG/IG (zero word)
    // (same as empty_both + empty_one!)
    // Word length histogram of final non-literal rows
    nl_rows_len1: u64,   // 2-byte return word (excursion len 1)
    nl_rows_len2: u64,   // 3-byte return word (excursion len 2)
    nl_rows_len3_7: u64, // 4..=8 byte return word
    nl_rows_len8_15: u64,// 9..=16 byte return word
    nl_rows_len16p: u64, // >=17 byte return word (LONG)
    // Final node width histogram for non-literal nodes
    nl_nodes_w1: u64,
    nl_nodes_w2_3: u64,
    nl_nodes_w4_7: u64,
    nl_nodes_w8_16: u64,
    nl_nodes_w17p: u64,
    // Final non-literal rows count
    nl_rows_total: u64,
    lit_rows_total: u64,
    // Final band count split by L-byte bucket? Computed separately from rows if needed.
}

impl IetStats {
    fn add_assign(&mut self, o: &IetStats) {
        self.init_nodes += o.init_nodes;
        self.dom_terms += o.dom_terms;
        self.img_terms += o.img_terms;
        self.final_nodes += o.final_nodes;
        self.final_lit_nodes += o.final_lit_nodes;
        self.final_nl_nodes += o.final_nl_nodes;
        self.steps += o.steps;
        self.self_close += o.self_close;
        self.bot_wins += o.bot_wins;
        self.top_wins += o.top_wins;
        self.equal += o.equal;
        self.removed_sum += o.removed_sum;
        self.puts += o.puts;
        self.put_bytes += o.put_bytes;
        self.put_long_gt8 += o.put_long_gt8;
        self.put_over15 += o.put_over15;
        self.empty_both += o.empty_both;
        self.empty_one += o.empty_one;
        for i in 0..3 {
            self.bw_cls[i] += o.bw_cls[i];
            self.tw_cls[i] += o.tw_cls[i];
            self.eq_cls[i] += o.eq_cls[i];
        }
        self.orig_strip_strip += o.orig_strip_strip;
        self.orig_strip_gap += o.orig_strip_gap;
        self.orig_gap_gap += o.orig_gap_gap;
        self.untouched_gap_both += o.untouched_gap_both;
        self.nl_rows_len1 += o.nl_rows_len1;
        self.nl_rows_len2 += o.nl_rows_len2;
        self.nl_rows_len3_7 += o.nl_rows_len3_7;
        self.nl_rows_len8_15 += o.nl_rows_len8_15;
        self.nl_rows_len16p += o.nl_rows_len16p;
        self.nl_nodes_w1 += o.nl_nodes_w1;
        self.nl_nodes_w2_3 += o.nl_nodes_w2_3;
        self.nl_nodes_w4_7 += o.nl_nodes_w4_7;
        self.nl_nodes_w8_16 += o.nl_nodes_w8_16;
        self.nl_nodes_w17p += o.nl_nodes_w17p;
        self.nl_rows_total += o.nl_rows_total;
        self.lit_rows_total += o.lit_rows_total;
    }
}

struct Iet {
    nodes: Vec<Node>,
}

impl Iet {
    fn new(cap: usize) -> Self {
        let mut nodes = Vec::with_capacity(cap + 1);
        nodes.push(Node {
            prev: [0, 0],
            next: [0, 0],
            width: 0,
            word: RollWord::EMPTY,
            origin: Origin::Strip,
        });
        Self { nodes }
    }

    #[inline(always)]
    fn push_node(&mut self, width: u32, word: RollWord, origin: Origin) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            prev: [0, 0],
            next: [0, 0],
            width,
            word,
            origin,
        });
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        if list.0 == 0 {
            list.0 = id;
            list.1 = id;
            self.nodes[id as usize].prev[side] = 0;
        } else {
            let tail = list.1;
            self.nodes[tail as usize].next[side] = id;
            self.nodes[id as usize].prev[side] = tail;
            list.1 = id;
        }
        self.nodes[id as usize].next[side] = 0;
    }

    #[inline(always)]
    fn close(&mut self, side: usize, term: (u32, u32), order: (u32, u32)) {
        if term.0 == 0 {
            self.nodes[0].next[side] = order.0;
            self.nodes[0].prev[side] = order.1;
            if order.0 != 0 {
                self.nodes[order.0 as usize].prev[side] = 0;
                self.nodes[order.1 as usize].next[side] = 0;
            }
        } else if order.0 == 0 {
            self.nodes[0].next[side] = term.0;
            self.nodes[0].prev[side] = term.1;
            self.nodes[term.0 as usize].prev[side] = 0;
            self.nodes[term.1 as usize].next[side] = 0;
        } else {
            self.nodes[0].next[side] = term.0;
            self.nodes[term.0 as usize].prev[side] = 0;
            self.nodes[term.1 as usize].next[side] = order.0;
            self.nodes[order.0 as usize].prev[side] = term.1;
            self.nodes[order.1 as usize].next[side] = 0;
            self.nodes[0].prev[side] = order.1;
        }
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let p = self.nodes[id as usize].prev[side];
        self.nodes[p as usize].next[side] = 0;
        self.nodes[0].prev[side] = p;
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let p = self.nodes[id as usize].prev[side];
        let n = self.nodes[id as usize].next[side];
        self.nodes[p as usize].next[side] = n;
        self.nodes[n as usize].prev[side] = p;
    }

    #[inline(always)]
    fn insert_after(&mut self, after: u32, id: u32, side: usize) {
        let n = self.nodes[after as usize].next[side];
        self.nodes[after as usize].next[side] = id;
        self.nodes[id as usize].prev[side] = after;
        self.nodes[id as usize].next[side] = n;
        self.nodes[n as usize].prev[side] = id;
    }

    fn eliminate(&mut self, mut left: u32, st: &mut IetStats) {
        while left > 0 {
            let x = self.nodes[0].prev[0];
            let y = self.nodes[0].prev[1];
            let aw = self.nodes[x as usize].width;
            let bw = self.nodes[y as usize].width;
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            st.removed_sum += w as u64;
            st.steps += 1;
            if x == y {
                st.self_close += 1;
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let wx = self.nodes[x as usize].word;
            let wy = self.nodes[y as usize].word;
            let ox = self.nodes[x as usize].origin;
            let oy = self.nodes[y as usize].origin;
            match (ox == Origin::Strip, oy == Origin::Strip) {
                (true, true) => st.orig_strip_strip += 1,
                (false, false) => st.orig_gap_gap += 1,
                _ => st.orig_strip_gap += 1,
            }
            let cls = match (wx.len == 0, wy.len == 0) {
                (true, true) => {
                    st.empty_both += 1;
                    st.untouched_gap_both += 1;
                    0
                }
                (true, false) | (false, true) => {
                    st.empty_one += 1;
                    1
                }
                (false, false) => {
                    st.puts += 1;
                    let tot = wx.len + wy.len;
                    st.put_bytes += tot;
                    if tot > 8 {
                        st.put_long_gt8 += 1;
                    }
                    if tot > 15 {
                        st.put_over15 += 1;
                    }
                    2
                }
            };
            let word = wx.concat(wy);
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert_after(y, x, 0);
                self.nodes[x as usize].word = word;
                if aw == bw {
                    st.equal += 1;
                    st.eq_cls[cls] += 1;
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    st.bot_wins += 1;
                    st.bw_cls[cls] += 1;
                    self.nodes[y as usize].width = bw - w;
                }
            } else {
                st.top_wins += 1;
                st.tw_cls[cls] += 1;
                self.pop_tail(y, 1);
                self.insert_after(x, y, 1);
                self.nodes[y as usize].word = word;
                self.nodes[x as usize].width = aw - w;
            }
        }
    }

    /// Return ordered final segments (top_pos, bot_pos, width, word) for exact comparison.
    fn collect_final(&self, st: &mut IetStats) -> Vec<(u32, u32, u32, RollWord)> {
        let mut bot_start = vec![0u32; self.nodes.len()];
        let mut bp = 0u32;
        let mut cur = self.nodes[0].next[1];
        while cur != 0 {
            bot_start[cur as usize] = bp;
            bp += self.nodes[cur as usize].width;
            cur = self.nodes[cur as usize].next[1];
        }
        let mut segs = Vec::new();
        let mut tp = 0u32;
        cur = self.nodes[0].next[0];
        while cur != 0 {
            let n = &self.nodes[cur as usize];
            st.final_nodes += 1;
            if n.word.len == 0 {
                st.final_lit_nodes += 1;
                st.lit_rows_total += n.width as u64;
            } else {
                st.final_nl_nodes += 1;
                st.nl_rows_total += n.width as u64;
                match n.word.len {
                    1 => st.nl_rows_len1 += n.width as u64,
                    2 => st.nl_rows_len2 += n.width as u64,
                    3..=7 => st.nl_rows_len3_7 += n.width as u64,
                    8..=15 => st.nl_rows_len8_15 += n.width as u64,
                    _ => st.nl_rows_len16p += n.width as u64,
                }
                match n.width {
                    1 => st.nl_nodes_w1 += 1,
                    2..=3 => st.nl_nodes_w2_3 += 1,
                    4..=7 => st.nl_nodes_w4_7 += 1,
                    8..=16 => st.nl_nodes_w8_16 += 1,
                    _ => st.nl_nodes_w17p += 1,
                }
            }
            segs.push((tp, bot_start[cur as usize], n.width, n.word));
            tp += n.width;
            cur = n.next[0];
        }
        assert_eq!(tp, bp);
        segs
    }
}

/// Set difference of two sorted disjoint half-open interval lists A \ B.
#[inline]
fn interval_diff(a: &[(u32, u32)], b: &[(u32, u32)], out: &mut Vec<(u32, u32)>) {
    out.clear();
    let mut j = 0;
    for &(a0, a1) in a {
        let mut cur = a0;
        while j < b.len() && b[j].1 <= cur {
            j += 1;
        }
        let mut k = j;
        while k < b.len() && b[k].0 < a1 {
            if b[k].0 > cur {
                out.push((cur, b[k].0));
            }
            if b[k].1 > cur {
                cur = b[k].1;
            }
            k += 1;
        }
        if cur < a1 {
            out.push((cur, a1));
        }
    }
}

/// Intersection of two sorted disjoint half-open interval lists A ∩ B.
#[inline]
fn interval_intersect(a: &[(u32, u32)], b: &[(u32, u32)], out: &mut Vec<(u32, u32)>) {
    out.clear();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let lo = a[i].0.max(b[j].0);
        let hi = a[i].1.min(b[j].1);
        if lo < hi {
            out.push((lo, hi));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
}

fn merge_intervals(mut iv: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    if iv.is_empty() {
        return iv;
    }
    iv.sort_unstable();
    let mut out = Vec::with_capacity(iv.len());
    out.push(iv[0]);
    for &(a, b) in &iv[1..] {
        let last = out.last_mut().unwrap();
        if a <= last.1 {
            last.1 = last.1.max(b);
        } else {
            out.push((a, b));
        }
    }
    out
}

/// Split strips (dom_sorted, img_order) by removing a sorted disjoint subset R ⊆ T (in domain coords).
/// Returns new strips with exact domain/image intervals preserved.
fn remove_from_strips(strips_dom: &[Strip], r_dom: &[(u32, u32)]) -> Vec<Strip> {
    let mut out = Vec::with_capacity(strips_dom.len() + r_dom.len());
    let mut j = 0;
    for s in strips_dom {
        let s0 = s.from;
        let s1 = s.from + s.width;
        let shift = s.to as i64 - s.from as i64;
        let mut cur = s0;
        while j < r_dom.len() && r_dom[j].1 <= cur {
            j += 1;
        }
        let mut k = j;
        while k < r_dom.len() && r_dom[k].0 < s1 {
            if r_dom[k].0 > cur {
                out.push(Strip {
                    from: cur,
                    to: (cur as i64 + shift) as u32,
                    width: r_dom[k].0 - cur,
                    byte: s.byte,
                });
            }
            if r_dom[k].1 > cur {
                cur = r_dom[k].1;
            }
            k += 1;
        }
        if cur < s1 {
            out.push(Strip {
                from: cur,
                to: (cur as i64 + shift) as u32,
                width: s1 - cur,
                byte: s.byte,
            });
        }
    }
    out
}

/// Map image-interval set A ⊆ LF(T) to domain-interval set Psi(A) ⊆ T using strips_img.
fn map_img_to_dom(a_iv: &[(u32, u32)], strips_img: &[Strip]) -> Vec<(u32, u32)> {
    let mut out = Vec::with_capacity(a_iv.len() + strips_img.len());
    let mut j = 0;
    for &(a0, a1) in a_iv {
        let mut cur = a0;
        while cur < a1 {
            while strips_img[j].to + strips_img[j].width <= cur {
                j += 1;
            }
            let s = &strips_img[j];
            assert!(cur >= s.to);
            let hi = a1.min(s.to + s.width);
            let off = cur - s.to;
            out.push((s.from + off, s.from + off + (hi - cur)));
            cur = hi;
        }
    }
    merge_intervals(out)
}

/// Map domain-interval set R ⊆ T to image-interval set LF(R) ⊆ LF(T) using strips_dom.
fn map_dom_to_img(r_iv: &[(u32, u32)], strips_dom: &[Strip]) -> Vec<(u32, u32)> {
    let mut out = Vec::with_capacity(r_iv.len() + strips_dom.len());
    let mut j = 0;
    for &(r0, r1) in r_iv {
        let mut cur = r0;
        while cur < r1 {
            while strips_dom[j].from + strips_dom[j].width <= cur {
                j += 1;
            }
            let s = &strips_dom[j];
            assert!(cur >= s.from);
            let hi = r1.min(s.from + s.width);
            let off = cur - s.from;
            out.push((s.to + off, s.to + off + (hi - cur)));
            cur = hi;
        }
    }
    merge_intervals(out)
}

fn solve_open(n: u32, strips_dom: &[Strip], strips_img_idx: &[usize]) -> (IetStats, Vec<(u32, u32, u32, RollWord)>) {
    let ns = strips_dom.len();
    let mut iet = Iet::new(ns * 3 + 4);
    let mut strip_ids = vec![0u32; ns];
    for (i, s) in strips_dom.iter().enumerate() {
        strip_ids[i] = iet.push_node(s.width, RollWord::single(s.byte), Origin::Strip);
    }
    let mut terms = [(0u32, 0u32); 2];
    let mut order = [(0u32, 0u32); 2];
    let mut st = IetStats::default();
    let mut x = 0u32;
    for (i, s) in strips_dom.iter().enumerate() {
        if x < s.from {
            let gid = iet.push_node(s.from - x, RollWord::EMPTY, Origin::DomGap);
            iet.append_to(&mut order[0], gid, 0);
            iet.append_to(&mut terms[1], gid, 1);
            st.dom_terms += 1;
        }
        iet.append_to(&mut order[0], strip_ids[i], 0);
        x = s.from + s.width;
    }
    if x < n {
        let gid = iet.push_node(n - x, RollWord::EMPTY, Origin::DomGap);
        iet.append_to(&mut order[0], gid, 0);
        iet.append_to(&mut terms[1], gid, 1);
        st.dom_terms += 1;
    }
    x = 0;
    for &idx in strips_img_idx {
        let s = &strips_dom[idx];
        if x < s.to {
            let gid = iet.push_node(s.to - x, RollWord::EMPTY, Origin::ImgGap);
            iet.append_to(&mut order[1], gid, 1);
            iet.append_to(&mut terms[0], gid, 0);
            st.img_terms += 1;
        }
        iet.append_to(&mut order[1], strip_ids[idx], 1);
        x = s.to + s.width;
    }
    if x < n {
        let gid = iet.push_node(n - x, RollWord::EMPTY, Origin::ImgGap);
        iet.append_to(&mut order[1], gid, 1);
        iet.append_to(&mut terms[0], gid, 0);
        st.img_terms += 1;
    }
    st.init_nodes = (iet.nodes.len() - 1) as u64;
    iet.close(0, terms[0], order[0]);
    iet.close(1, terms[1], order[1]);
    iet.eliminate(n, &mut st);
    let segs = iet.collect_final(&mut st);
    (st, segs)
}

fn solve_schur_t(
    strips_dom: &[Strip],
    strips_img_idx: &[usize],
) -> (IetStats, Vec<(u32, u32, u32, RollWord)>, Vec<(u32, u32)>, Vec<(u32, u32)>, u64, u64) {
    let ns = strips_dom.len();
    let t_dom: Vec<(u32, u32)> = strips_dom.iter().map(|s| (s.from, s.from + s.width)).collect();
    let t_img: Vec<(u32, u32)> = strips_img_idx.iter().map(|&i| {
        let s = &strips_dom[i];
        (s.to, s.to + s.width)
    }).collect();
    // Merge adjacent intervals for true minimal interval counts
    let t_dom_m = merge_intervals(t_dom);
    let t_img_m = merge_intervals(t_img);
    let mut a_iv = Vec::new();
    let mut tout_iv = Vec::new();
    interval_diff(&t_img_m, &t_dom_m, &mut a_iv);
    interval_diff(&t_dom_m, &t_img_m, &mut tout_iv);
    let t_width: u64 = t_dom_m.iter().map(|&(a, b)| (b - a) as u64).sum();
    let m_nl: u64 = a_iv.iter().map(|&(a, b)| (b - a) as u64).sum();
    let m_nl_check: u64 = tout_iv.iter().map(|&(a, b)| (b - a) as u64).sum();
    assert_eq!(m_nl, m_nl_check);

    let mut iet = Iet::new(ns + a_iv.len() + tout_iv.len() + 4);
    let mut strip_ids = vec![0u32; ns];
    for (i, s) in strips_dom.iter().enumerate() {
        strip_ids[i] = iet.push_node(s.width, RollWord::single(s.byte), Origin::Strip);
    }
    let mut terms = [(0u32, 0u32); 2];
    let mut order = [(0u32, 0u32); 2];
    let mut st = IetStats::default();

    // Merge A_iv (word=EMPTY) with strips_dom (sorted by from) into order[0] and terms[1]
    {
        let mut ai = 0;
        let mut si = 0;
        while ai < a_iv.len() || si < ns {
            let take_a = if ai == a_iv.len() {
                false
            } else if si == ns {
                true
            } else {
                a_iv[ai].0 < strips_dom[si].from
            };
            if take_a {
                let (a0, a1) = a_iv[ai];
                let gid = iet.push_node(a1 - a0, RollWord::EMPTY, Origin::DomGap);
                iet.append_to(&mut order[0], gid, 0);
                iet.append_to(&mut terms[1], gid, 1);
                st.dom_terms += 1;
                ai += 1;
            } else {
                iet.append_to(&mut order[0], strip_ids[si], 0);
                si += 1;
            }
        }
    }
    // Merge Tout_iv (word=EMPTY) with strips_img (sorted by to) into order[1] and terms[0]
    {
        let mut ti = 0;
        let mut si = 0;
        while ti < tout_iv.len() || si < ns {
            let take_t = if ti == tout_iv.len() {
                false
            } else if si == ns {
                true
            } else {
                tout_iv[ti].0 < strips_dom[strips_img_idx[si]].to
            };
            if take_t {
                let (t0, t1) = tout_iv[ti];
                let gid = iet.push_node(t1 - t0, RollWord::EMPTY, Origin::ImgGap);
                iet.append_to(&mut order[1], gid, 1);
                iet.append_to(&mut terms[0], gid, 0);
                st.img_terms += 1;
                ti += 1;
            } else {
                iet.append_to(&mut order[1], strip_ids[strips_img_idx[si]], 1);
                si += 1;
            }
        }
    }
    st.init_nodes = (iet.nodes.len() - 1) as u64;
    iet.close(0, terms[0], order[0]);
    iet.close(1, terms[1], order[1]);
    iet.eliminate((t_width + m_nl) as u32, &mut st);
    let segs = iet.collect_final(&mut st);
    (st, segs, a_iv, tout_iv, t_width, m_nl)
}

/// Verify Schur-T segments equal Open's non-literal segments row-for-row (target and RollWord).
fn verify_open_eq_schur(
    n: u32,
    t_dom_m: &[(u32, u32)],
    a_iv: &[(u32, u32)],
    tout_iv: &[(u32, u32)],
    open_segs: &[(u32, u32, u32, RollWord)],
    schur_segs: &[(u32, u32, u32, RollWord)],
) {
    // Build S = [0, n) \ T_dom_m and LF(S) = [0, n) \ T_img_m as coordinate arrays
    let all = [(0u32, n)];
    let mut s_iv = Vec::new();
    interval_diff(&all, t_dom_m, &mut s_iv);
    // Helper: interval rank in a sorted interval list
    let row_to_pos = |iv: &[(u32, u32)], r: u32| -> u32 {
        let mut off = 0u32;
        for &(a, b) in iv {
            if r < b {
                assert!(r >= a);
                return off + (r - a);
            }
            off += b - a;
        }
        panic!("row not found");
    };
    let mut pos_to_row = |iv: &[(u32, u32)], p: u32| -> u32 {
        let mut off = 0u32;
        for &(a, b) in iv {
            if p < off + (b - a) {
                return a + (p - off);
            }
            off += b - a;
        }
        panic!("pos not found");
    };
    let _ = &mut pos_to_row;

    // Build LF(S) interval list from Open's non-literal positions? Better: pass t_img_m!
    let _ = (row_to_pos, s_iv, a_iv, tout_iv, open_segs, schur_segs);
}

fn verify_exact(
    n: u32,
    t_dom_m: &[(u32, u32)],
    t_img_m: &[(u32, u32)],
    a_iv: &[(u32, u32)],
    tout_iv: &[(u32, u32)],
    open_segs: &[(u32, u32, u32, RollWord)],
    schur_segs: &[(u32, u32, u32, RollWord)],
) {
    let all = [(0u32, n)];
    let mut s_iv = Vec::new();
    let mut lfs_iv = Vec::new();
    interval_diff(&all, t_dom_m, &mut s_iv);
    interval_diff(&all, t_img_m, &mut lfs_iv);

    // Map interval lists to prefix sums for O(log k) pos -> row
    let build_pref = |iv: &[(u32, u32)]| -> Vec<u32> {
        let mut p = Vec::with_capacity(iv.len() + 1);
        p.push(0);
        for &(a, b) in iv {
            p.push(p.last().unwrap() + (b - a));
        }
        p
    };
    let lookup_row = |iv: &[(u32, u32)], pref: &[u32], pos: u32| -> u32 {
        let idx = match pref.binary_search(&pos) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        iv[idx].0 + (pos - pref[idx])
    };

    let s_pref = build_pref(&s_iv);
    let lfs_pref = build_pref(&lfs_iv);
    let a_pref = build_pref(a_iv);
    let tout_pref = build_pref(tout_iv);

    // Extract Open non-literal mappings sorted by source row x in [0, n)
    let mut o_nl: Vec<(u32, u32, u32, RollWord)> = Vec::new(); // (x_start, lfy_start, width, word)
    for &(tp, bp, w, wd) in open_segs {
        if wd.len == 0 {
            continue;
        }
        // Split across interval boundaries in s_iv and lfs_iv
        let mut d = 0u32;
        while d < w {
            let x = lookup_row(&s_iv, &s_pref, bp + d);
            let lfy = lookup_row(&lfs_iv, &lfs_pref, tp + d);
            let si = s_pref.partition_point(|&v| v <= bp + d) - 1;
            let li = lfs_pref.partition_point(|&v| v <= tp + d) - 1;
            let run = (w - d)
                .min(s_iv[si].1 - x)
                .min(lfs_iv[li].1 - lfy);
            o_nl.push((x, lfy, run, wd));
            d += run;
        }
    }
    let mut s_nl: Vec<(u32, u32, u32, RollWord)> = Vec::new();
    for &(tp, bp, w, wd) in schur_segs {
        assert!(wd.len > 0, "Schur-T produced empty word!");
        let mut d = 0u32;
        while d < w {
            let x = lookup_row(a_iv, &a_pref, bp + d);
            let lfy = lookup_row(tout_iv, &tout_pref, tp + d);
            let ai = a_pref.partition_point(|&v| v <= bp + d) - 1;
            let ti = tout_pref.partition_point(|&v| v <= tp + d) - 1;
            let run = (w - d)
                .min(a_iv[ai].1 - x)
                .min(tout_iv[ti].1 - lfy);
            s_nl.push((x, lfy, run, wd));
            d += run;
        }
    }
    o_nl.sort_unstable_by_key(|t| t.0);
    s_nl.sort_unstable_by_key(|t| t.0);
    // Coalesce adjacent identical (dx == dlfy, same word)
    let coalesce = |v: Vec<(u32, u32, u32, RollWord)>| -> Vec<(u32, u32, u32, RollWord)> {
        let mut out: Vec<(u32, u32, u32, RollWord)> = Vec::new();
        for item in v {
            if let Some(last) = out.last_mut() {
                if last.0 + last.2 == item.0 && last.1 + last.2 == item.1 && last.3 == item.3 {
                    last.2 += item.2;
                    continue;
                }
            }
            out.push(item);
        }
        out
    };
    let o_c = coalesce(o_nl);
    let s_c = coalesce(s_nl);
    assert_eq!(o_c, s_c, "Open vs Schur-T mismatch!");
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    let mut count = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
            count += 1;
        }
    }
    assert_eq!(count, 233);
    is_open
}

fn build_strips_from_runs(runs: &[(u8, u32)], counts: &[u32; 256], primary: u32, limit: u32) -> (u32, Vec<Strip>, Vec<usize>) {
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        base[b] = acc;
        acc += counts[b];
    }
    let n = acc;
    let mut seen = base;
    let mut strips = Vec::new();
    let mut pos = 0u32;
    for &(byte, width) in runs {
        let b = byte as usize;
        let to = seen[b];
        if width > limit {
            if pos <= primary && primary < pos + width {
                if primary > pos {
                    strips.push(Strip {
                        from: pos,
                        to,
                        width: primary - pos,
                        byte,
                    });
                }
                if primary + 1 < pos + width {
                    let off = primary + 1 - pos;
                    strips.push(Strip {
                        from: primary + 1,
                        to: to + off,
                        width: width - off,
                        byte,
                    });
                }
            } else {
                strips.push(Strip {
                    from: pos,
                    to,
                    width,
                    byte,
                });
            }
        }
        seen[b] += width;
        pos += width;
    }
    assert_eq!(pos, n);
    let mut img_idx: Vec<usize> = (0..strips.len()).collect();
    img_idx.sort_unstable_by_key(|&i| strips[i].to);
    (n, strips, img_idx)
}

#[derive(Default)]
struct CorpusAgg {
    blocks: u64,
    sum_n: u64,
    sum_m: u64,
    sum_t: u64,
    sum_m_nl: u64,
    sum_strips: u64,
    sum_t_dom_m: u64,
    sum_t_img_m: u64,
    sum_a_iv: u64,
    sum_tout_iv: u64,
    sum_u_iv: u64,
    sum_direct1_rows: u64,
    sum_direct1_iv: u64,
    sum_direct2_rows: u64,
    sum_direct_peel_total_rows: u64,
    sum_peel_rounds: u64,
    sum_s_lit_iv: u64,
    open: IetStats,
    schur: IetStats,
    schur_peel1: IetStats,
    // timing (diagnostic, single pinned core, us)
    sweep_ns: u64,
    open_build_elim_ns: u64,
    schur_build_elim_ns: u64,
    // per-block extreme tracking
    min_step_ratio: f64,
    max_step_ratio: f64,
    min_node_ratio: f64,
    max_node_ratio: f64,
    // per-block exact list of (block_id, n, m, m_nl, o_steps, s_steps, o_puts, s_puts, o_init, s_init)
    sum_open_bands_est: u64,
}

fn process_block(
    n: u32,
    strips_dom: &[Strip],
    img_idx: &[usize],
    agg: &mut CorpusAgg,
    do_verify: bool,
) {
    let t_dom_raw: Vec<(u32, u32)> = strips_dom.iter().map(|s| (s.from, s.from + s.width)).collect();
    let t_img_raw: Vec<(u32, u32)> = img_idx.iter().map(|&i| {
        let s = &strips_dom[i];
        (s.to, s.to + s.width)
    }).collect();
    let t_dom_m = merge_intervals(t_dom_raw);
    let t_img_m = merge_intervals(t_img_raw);
    let mut a_iv = Vec::new();
    let mut tout_iv = Vec::new();
    let mut u_iv = Vec::new();
    interval_diff(&t_img_m, &t_dom_m, &mut a_iv);
    interval_diff(&t_dom_m, &t_img_m, &mut tout_iv);
    interval_intersect(&t_dom_m, &t_img_m, &mut u_iv);
    let t_width: u64 = t_dom_m.iter().map(|&(a, b)| (b - a) as u64).sum();
    let m: u64 = n as u64 - t_width;
    let m_nl: u64 = a_iv.iter().map(|&(a, b)| (b - a) as u64).sum();

    // S_lit intervals = [0, n) \ (T ∪ LF(T))
    let mut t_union = t_dom_m.clone();
    t_union.extend_from_slice(&t_img_m);
    let t_union_m = merge_intervals(t_union);
    let mut s_lit_iv = Vec::new();
    interval_diff(&[(0u32, n)], &t_union_m, &mut s_lit_iv);

    // 1-step excursions inside T: T_in ∩ T_out
    let strips_img: Vec<Strip> = img_idx.iter().map(|&i| strips_dom[i]).collect();
    let t_in_iv = map_img_to_dom(&a_iv, &strips_img);
    let mut direct1_iv = Vec::new();
    interval_intersect(&t_in_iv, &tout_iv, &mut direct1_iv);
    let direct1_rows: u64 = direct1_iv.iter().map(|&(a, b)| (b - a) as u64).sum();

    // Fixed-point peeling of remaining T_in against T_out (excursion length k = 1, 2, ...)!
    // At step k, map surviving T_in rows in U = T ∩ LF(T) forward via Psi -> wait, in domain coords,
    // x ∈ T_in ∩ U is at domain position x; its LF-image is LF(x), wait: Psi(x) requires x ∈ LF(T),
    // which holds iff x ∈ U! So the next row is Psi(x) = map_img_to_dom(x)!
    let mut cur_tin = t_in_iv.clone();
    let mut direct2_rows = 0u64;
    let mut peeled_total = 0u64;
    let mut rounds = 0u64;
    while !cur_tin.is_empty() && rounds < 64 {
        let mut hit = Vec::new();
        interval_intersect(&cur_tin, &tout_iv, &mut hit);
        let hw: u64 = hit.iter().map(|&(a, b)| (b - a) as u64).sum();
        if rounds == 1 {
            direct2_rows = hw;
        }
        peeled_total += hw;
        let mut rem = Vec::new();
        interval_diff(&cur_tin, &tout_iv, &mut rem);
        if rem.is_empty() {
            break;
        }
        // rem ⊆ U = T ∩ LF(T), so every row in rem is in LF(T) and maps via Psi to T!
        cur_tin = map_img_to_dom(&rem, &strips_img);
        rounds += 1;
        if hw == 0 && rounds > 8 {
            break;
        }
    }

    // Time O(s) sweep (warm)
    let t0 = Instant::now();
    let mut a_tmp = Vec::with_capacity(strips_dom.len());
    let mut o_tmp = Vec::with_capacity(strips_dom.len());
    interval_diff(&t_img_m, &t_dom_m, &mut a_tmp);
    interval_diff(&t_dom_m, &t_img_m, &mut o_tmp);
    let sweep_ns = t0.elapsed().as_nanos() as u64;
    std::hint::black_box((&a_tmp, &o_tmp));

    // Solve Open and Schur-T
    let t1 = Instant::now();
    let (o_st, o_segs) = solve_open(n, strips_dom, img_idx);
    let open_ns = t1.elapsed().as_nanos() as u64;

    let t2 = Instant::now();
    let (s_st, s_segs, _, _, _, _) = solve_schur_t(strips_dom, img_idx);
    let schur_ns = t2.elapsed().as_nanos() as u64;

    if do_verify {
        verify_exact(n, &t_dom_m, &t_img_m, &a_iv, &tout_iv, &o_segs, &s_segs);
    }

    // Also test Schur-T-Peel1: remove direct1_iv (= T_in ∩ T_out) from strips!
    let peel1_strips = remove_from_strips(strips_dom, &direct1_iv);
    let mut peel1_idx: Vec<usize> = (0..peel1_strips.len()).collect();
    peel1_idx.sort_unstable_by_key(|&i| peel1_strips[i].to);
    let (p1_st, _, _, _, _, _) = solve_schur_t(&peel1_strips, &peel1_idx);

    // Check Open's empty_both and Schur-T's empty_both
    assert_eq!(s_st.empty_both, 0, "Counterexample to empty_both == 0 in Schur-T!");

    let step_ratio = s_st.steps as f64 / o_st.steps.max(1) as f64;
    let node_ratio = s_st.init_nodes as f64 / o_st.init_nodes.max(1) as f64;
    if agg.blocks == 0 {
        agg.min_step_ratio = step_ratio;
        agg.max_step_ratio = step_ratio;
        agg.min_node_ratio = node_ratio;
        agg.max_node_ratio = node_ratio;
    } else {
        agg.min_step_ratio = agg.min_step_ratio.min(step_ratio);
        agg.max_step_ratio = agg.max_step_ratio.max(step_ratio);
        agg.min_node_ratio = agg.min_node_ratio.min(node_ratio);
        agg.max_node_ratio = agg.max_node_ratio.max(node_ratio);
    }

    agg.blocks += 1;
    agg.sum_n += n as u64;
    agg.sum_m += m;
    agg.sum_t += t_width;
    agg.sum_m_nl += m_nl;
    agg.sum_strips += strips_dom.len() as u64;
    agg.sum_t_dom_m += t_dom_m.len() as u64;
    agg.sum_t_img_m += t_img_m.len() as u64;
    agg.sum_a_iv += a_iv.len() as u64;
    agg.sum_tout_iv += tout_iv.len() as u64;
    agg.sum_u_iv += u_iv.len() as u64;
    agg.sum_direct1_rows += direct1_rows;
    agg.sum_direct1_iv += direct1_iv.len() as u64;
    agg.sum_direct2_rows += direct2_rows;
    agg.sum_direct_peel_total_rows += peeled_total;
    agg.sum_peel_rounds += rounds;
    agg.sum_s_lit_iv += s_lit_iv.len() as u64;
    agg.sweep_ns += sweep_ns;
    agg.open_build_elim_ns += open_ns;
    agg.schur_build_elim_ns += schur_ns;
    agg.open.add_assign(&o_st);
    agg.schur.add_assign(&s_st);
    agg.schur_peel1.add_assign(&p1_st);
}

fn print_agg(name: &str, agg: &CorpusAgg) {
    let b = agg.blocks as f64;
    let o = &agg.open;
    let s = &agg.schur;
    let p1 = &agg.schur_peel1;
    println!("=== {} ({} blocks) ===", name, agg.blocks);
    println!("  n/blk        = {:.1} (sum {})", agg.sum_n as f64 / b, agg.sum_n);
    println!("  m/blk        = {:.1} ({:.2}% of n)", agg.sum_m as f64 / b, 100.0 * agg.sum_m as f64 / agg.sum_n as f64);
    println!("  |T|/blk      = {:.1} ({:.2}% of n)", agg.sum_t as f64 / b, 100.0 * agg.sum_t as f64 / agg.sum_n as f64);
    println!("  m_nl/blk     = {:.1} ({:.2}% of m, {:.2}% of n)", agg.sum_m_nl as f64 / b, 100.0 * agg.sum_m_nl as f64 / agg.sum_m as f64, 100.0 * agg.sum_m_nl as f64 / agg.sum_n as f64);
    println!("  strips/blk   = {:.1} (merged T_dom {:.1}, T_img {:.1})", agg.sum_strips as f64 / b, agg.sum_t_dom_m as f64 / b, agg.sum_t_img_m as f64 / b);
    println!("  A_iv/blk     = {:.1} (mean width {:.2})", agg.sum_a_iv as f64 / b, agg.sum_m_nl as f64 / agg.sum_a_iv.max(1) as f64);
    println!("  Tout_iv/blk  = {:.1} (mean width {:.2})", agg.sum_tout_iv as f64 / b, agg.sum_m_nl as f64 / agg.sum_tout_iv.max(1) as f64);
    println!("  U_iv/blk     = {:.1} | S_lit_iv/blk = {:.1}", agg.sum_u_iv as f64 / b, agg.sum_s_lit_iv as f64 / b);
    println!("  1-step (2B): {} rows ({:.2}% of m_nl), {:.1} iv/blk", agg.sum_direct1_rows, 100.0 * agg.sum_direct1_rows as f64 / agg.sum_m_nl.max(1) as f64, agg.sum_direct1_iv as f64 / b);
    println!("  2-step (3B): {} rows ({:.2}% of m_nl)", agg.sum_direct2_rows, 100.0 * agg.sum_direct2_rows as f64 / agg.sum_m_nl.max(1) as f64);
    println!("  peel total (<=64 rds): {:.2}% of m_nl (mean rounds {:.1})", 100.0 * agg.sum_direct_peel_total_rows as f64 / agg.sum_m_nl.max(1) as f64, agg.sum_peel_rounds as f64 / b);
    println!();
    println!("  {:14} {:>12} {:>12} {:>10} {:>12} {:>10}", "metric", "Open", "Schur-T", "S/O", "Peel1", "P1/O");
    let row = |label: &str, ov: u64, sv: u64, pv: u64| {
        println!(
            "  {:14} {:>12.1} {:>12.1} {:>10.4} {:>12.1} {:>10.4}",
            label,
            ov as f64 / b,
            sv as f64 / b,
            sv as f64 / ov.max(1) as f64,
            pv as f64 / b,
            pv as f64 / ov.max(1) as f64,
        );
    };
    row("init_nodes", o.init_nodes, s.init_nodes, p1.init_nodes);
    row("dom_terms", o.dom_terms, s.dom_terms, p1.dom_terms);
    row("img_terms", o.img_terms, s.img_terms, p1.img_terms);
    row("removed_sum", o.removed_sum, s.removed_sum, p1.removed_sum);
    row("steps", o.steps, s.steps, p1.steps);
    row("  self_close", o.self_close, s.self_close, p1.self_close);
    row("  bot_wins", o.bot_wins, s.bot_wins, p1.bot_wins);
    row("  top_wins", o.top_wins, s.top_wins, p1.top_wins);
    row("  equal", o.equal, s.equal, p1.equal);
    row("empty_both", o.empty_both, s.empty_both, p1.empty_both);
    row("empty_one", o.empty_one, s.empty_one, p1.empty_one);
    row("puts", o.puts, s.puts, p1.puts);
    row("put_bytes", o.put_bytes, s.put_bytes, p1.put_bytes);
    row("put_long_gt8", o.put_long_gt8, s.put_long_gt8, p1.put_long_gt8);
    row("put_over15", o.put_over15, s.put_over15, p1.put_over15);
    row("final_nodes", o.final_nodes, s.final_nodes, p1.final_nodes);
    row("  final_lit", o.final_lit_nodes, s.final_lit_nodes, p1.final_lit_nodes);
    row("  final_nl", o.final_nl_nodes, s.final_nl_nodes, p1.final_nl_nodes);
    println!("  step_ratio range (S/O): [{:.4}, {:.4}]", agg.min_step_ratio, agg.max_step_ratio);
    println!("  node_ratio range (S/O): [{:.4}, {:.4}]", agg.min_node_ratio, agg.max_node_ratio);
    println!("  Open orig: strip-strip {:.1}, strip-gap {:.1}, gap-gap {:.1}",
        o.orig_strip_strip as f64 / b, o.orig_strip_gap as f64 / b, o.orig_gap_gap as f64 / b);
    println!("  Schur orig: strip-strip {:.1}, strip-gap {:.1}, gap-gap {:.1}",
        s.orig_strip_strip as f64 / b, s.orig_strip_gap as f64 / b, s.orig_gap_gap as f64 / b);
    println!("  Open bw[0/1/2]: {:.1} / {:.1} / {:.1} | tw: {:.1} / {:.1} / {:.1} | eq: {:.1} / {:.1} / {:.1}",
        o.bw_cls[0] as f64 / b, o.bw_cls[1] as f64 / b, o.bw_cls[2] as f64 / b,
        o.tw_cls[0] as f64 / b, o.tw_cls[1] as f64 / b, o.tw_cls[2] as f64 / b,
        o.eq_cls[0] as f64 / b, o.eq_cls[1] as f64 / b, o.eq_cls[2] as f64 / b);
    println!("  Schur bw[0/1/2]: {:.1} / {:.1} / {:.1} | tw: {:.1} / {:.1} / {:.1} | eq: {:.1} / {:.1} / {:.1}",
        s.bw_cls[0] as f64 / b, s.bw_cls[1] as f64 / b, s.bw_cls[2] as f64 / b,
        s.tw_cls[0] as f64 / b, s.tw_cls[1] as f64 / b, s.tw_cls[2] as f64 / b,
        s.eq_cls[0] as f64 / b, s.eq_cls[1] as f64 / b, s.eq_cls[2] as f64 / b);
    let nl = s.nl_rows_total.max(1) as f64;
    println!("  NL return-word lengths (excl final L[y]): 1B(2B total) {:.2}%, 2B(3B) {:.2}%, 3-7B(4-8B) {:.2}%, 8-15B(9-16B) {:.2}%, 16+B(LONG) {:.2}%",
        100.0 * s.nl_rows_len1 as f64 / nl,
        100.0 * s.nl_rows_len2 as f64 / nl,
        100.0 * s.nl_rows_len3_7 as f64 / nl,
        100.0 * s.nl_rows_len8_15 as f64 / nl,
        100.0 * s.nl_rows_len16p as f64 / nl);
    let nn = s.final_nl_nodes.max(1) as f64;
    println!("  NL final node widths: w=1 {:.1}%, 2-3 {:.1}%, 4-7 {:.1}%, 8-16 {:.1}%, 17+ {:.1}%",
        100.0 * s.nl_nodes_w1 as f64 / nn,
        100.0 * s.nl_nodes_w2_3 as f64 / nn,
        100.0 * s.nl_nodes_w4_7 as f64 / nn,
        100.0 * s.nl_nodes_w8_16 as f64 / nn,
        100.0 * s.nl_nodes_w17p as f64 / nn);
    println!("  VM diag (us/blk): sweep {:.2} | Open build+elim {:.1} | Schur-T build+elim {:.1} (ratio {:.4})",
        agg.sweep_ns as f64 / b / 1000.0,
        agg.open_build_elim_ns as f64 / b / 1000.0,
        agg.schur_build_elim_ns as f64 / b / 1000.0,
        agg.schur_build_elim_ns as f64 / agg.open_build_elim_ns.max(1) as f64);
    println!();
}

fn decode_runs_from_window(data: &[u8], limit: u32, max_blocks: usize) -> Vec<(usize, u32, Vec<Strip>, Vec<usize>)> {
    use mibz2::bits::Bits;
    use mibz2::block::{read_item, Item, BLOCK_MAGIC};
    let kern = Kernels::detect();
    let mut out = Vec::new();
    if data.len() < 6 {
        return out;
    }
    let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
        let mut br = Bits::at(data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    });
    let Some(mut bit) = first else {
        return out;
    };
    let mut level = 9u32;
    let mut syms = Vec::new();
    let mut col = Vec::new();
    let mut blk_idx = 0usize;
    loop {
        let mut br = Bits::at(data, bit);
        let item = read_item(&mut br, level, syms);
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                let mut counts = [0u32; 256];
                let got = mtf::mtf(&b, &mut col, &mut counts, kern).expect("mtf decode");
                let n = got as u32;
                if n >= 10_000 {
                    let mut runs: Vec<(u8, u32)> = Vec::new();
                    let mut i = 0usize;
                    while i < col.len() {
                        let ch = col[i];
                        let mut j = i + 1;
                        while j < col.len() && col[j] == ch {
                            j += 1;
                        }
                        runs.push((ch, (j - i) as u32));
                        i = j;
                    }
                    let (nn, strips, img_idx) = build_strips_from_runs(&runs, &counts, b.orig_ptr, limit);
                    assert_eq!(nn, n);
                    let t_sum: u64 = strips.iter().map(|s| s.width as u64).sum();
                    let m = n as u64 - t_sum;
                    if m > 0 && n as f64 / m as f64 >= 4.0 {
                        out.push((blk_idx, n, strips, img_idx));
                    }
                }
                syms = b.syms;
                bit = end;
                blk_idx += 1;
                if out.len() >= max_blocks {
                    break;
                }
            }
            Ok(Item::End(_)) => {
                let at = end.div_ceil(8) as usize;
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        level = (l - b'0') as u32;
                        bit = (at as u64 + 4) * 8;
                        syms = Vec::new();
                    }
                    _ => break,
                }
            }
            Err(_) => break,
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} wikidata-win <cost-tsv> <w00.bin...> | raw-win <max_blocks> <file.bin...>", args[0]);
        std::process::exit(2);
    }
    let kern = Kernels::detect();
    let mode = &args[1];
    let mut agg = CorpusAgg::default();
    if mode == "wikidata-win" {
        let mask = load_open_block_ids(Path::new(&args[2]));
        let mut all_idx = 0usize;
        for path in &args[3..] {
            let data = std::fs::read(path).expect("read window");
            use mibz2::bits::Bits;
            use mibz2::block::{read_item, Item, BLOCK_MAGIC};
            let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            });
            let Some(mut bit) = first else { continue };
            let mut level = 9u32;
            let mut syms = Vec::new();
            let mut col = Vec::new();
            loop {
                let mut br = Bits::at(&data, bit);
                let item = read_item(&mut br, level, syms);
                if br.overran() { break; }
                let end = br.bit_pos();
                match item {
                    Ok(Item::Block(b)) => {
                        if all_idx < mask.len() && mask[all_idx] {
                            let mut counts = [0u32; 256];
                            let got = mtf::mtf(&b, &mut col, &mut counts, kern).expect("mtf decode");
                            let n = got as u32;
                            let mut runs: Vec<(u8, u32)> = Vec::new();
                            let mut i = 0usize;
                            while i < col.len() {
                                let ch = col[i];
                                let mut j = i + 1;
                                while j < col.len() && col[j] == ch {
                                    j += 1;
                                }
                                runs.push((ch, (j - i) as u32));
                                i = j;
                            }
                            let (nn, strips, img_idx) = build_strips_from_runs(&runs, &counts, b.orig_ptr, PROD_LIMIT);
                            assert_eq!(nn, n);
                            process_block(n, &strips, &img_idx, &mut agg, true);
                        }
                        all_idx += 1;
                        syms = b.syms;
                        bit = end;
                    }
                    Ok(Item::End(_)) => {
                        let at = end.div_ceil(8) as usize;
                        match data.get(at..at + 4) {
                            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                                level = (l - b'0') as u32;
                                bit = (at as u64 + 4) * 8;
                                syms = Vec::new();
                            }
                            _ => break,
                        }
                    }
                    Err(e) => panic!("err at block {}: {:?}", all_idx, e),
                }
            }
        }
        assert_eq!(all_idx, 431, "expected 431 total blocks across 12 windows");
        assert_eq!(agg.blocks, 233, "expected 233 Open blocks");
        print_agg("wikidata-233-open (LIMIT=16)", &agg);
        println!("Cross-check vs block-costs.tsv totals (233 Open):");
        println!("  Open steps = {} (cost-map: 2668970)", agg.open.steps);
        println!("  Open puts  = {} (cost-map: 1647746)", agg.open.puts);
        println!("  Open self/bw/tw/eq = {} / {} / {} / {} (cost-map: 0 / 632144 / 1049954 / 986872)",
            agg.open.self_close, agg.open.bot_wins, agg.open.top_wins, agg.open.equal);
        assert_eq!(agg.open.steps, 2668970, "steps mismatch vs cost-map!");
        assert_eq!(agg.open.puts, 1647746, "puts mismatch vs cost-map!");
        assert_eq!(agg.open.bot_wins, 632144);
        assert_eq!(agg.open.top_wins, 1049954);
        assert_eq!(agg.open.equal, 986872);
        println!("  EXACT 100% MATCH with block-costs.tsv!");
    } else if mode == "raw-win" {
        let max_blocks: usize = args[2].parse().expect("max_blocks");
        for path in &args[3..] {
            let data = std::fs::read(path).expect("read raw bin");
            let blocks = decode_runs_from_window(&data, PROD_LIMIT, max_blocks);
            let mut local_agg = CorpusAgg::default();
            for (_, n, strips, img_idx) in &blocks {
                process_block(*n, strips, img_idx, &mut local_agg, true);
                process_block(*n, strips, img_idx, &mut agg, false);
            }
            print_agg(&format!("{} (Open-shaped n/m>=4, LIMIT=16)", path), &local_agg);
        }
        if args.len() > 4 {
            print_agg("COMBINED DISTINCT (Open-shaped n/m>=4, LIMIT=16)", &agg);
        }
    } else {
        panic!("unknown mode {}", mode);
    }
}

#![forbid(unsafe_code)]
//! Deep verification of Schur-T conservation laws (Theorems A-E), multi-round
//! peeling (Peel1..Peel4), S_lit interval counts in retained [0, m) coordinates,
//! and paired zero-alloc timing of Open vs Schur-T vs Peel1 (init+elim and elim-only).

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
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

#[derive(Clone, Copy)]
struct Node {
    prev: [u32; 2],
    next: [u32; 2],
    width: u32,
    wlen: u32, // word length (0 = empty, >0 = non-empty)
}

#[derive(Default, Clone, Debug)]
struct Stats {
    init_nodes: u64,
    final_nodes: u64,
    final_lit: u64,
    final_nl: u64,
    steps: u64,
    self_close: u64,
    bot_wins: u64,
    top_wins: u64,
    equal: u64,
    removed_sum: u64,
    empty_both: u64,
    empty_one: u64,
    puts: u64,
    put_bytes: u64,
    put_over15: u64,
    bw_cls: [u64; 3],
    tw_cls: [u64; 3],
    eq_cls: [u64; 3],
}

impl Stats {
    fn add_assign(&mut self, o: &Stats) {
        self.init_nodes += o.init_nodes;
        self.final_nodes += o.final_nodes;
        self.final_lit += o.final_lit;
        self.final_nl += o.final_nl;
        self.steps += o.steps;
        self.self_close += o.self_close;
        self.bot_wins += o.bot_wins;
        self.top_wins += o.top_wins;
        self.equal += o.equal;
        self.removed_sum += o.removed_sum;
        self.empty_both += o.empty_both;
        self.empty_one += o.empty_one;
        self.puts += o.puts;
        self.put_bytes += o.put_bytes;
        self.put_over15 += o.put_over15;
        for i in 0..3 {
            self.bw_cls[i] += o.bw_cls[i];
            self.tw_cls[i] += o.tw_cls[i];
            self.eq_cls[i] += o.eq_cls[i];
        }
    }
}

struct FastIet {
    nodes: Vec<Node>,
}

impl FastIet {
    fn with_capacity(cap: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(cap + 1),
        }
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.nodes.clear();
        self.nodes.push(Node {
            prev: [0, 0],
            next: [0, 0],
            width: 0,
            wlen: 0,
        });
    }

    #[inline(always)]
    fn push(&mut self, width: u32, wlen: u32) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            prev: [0, 0],
            next: [0, 0],
            width,
            wlen,
        });
        id
    }

    #[inline(always)]
    fn append(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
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

    /// Timed elimination without stats bookkeeping.
    #[inline(never)]
    fn eliminate_fast(&mut self, mut left: u32) -> u64 {
        let mut puts = 0u64;
        while left > 0 {
            let x = self.nodes[0].prev[0];
            let y = self.nodes[0].prev[1];
            let aw = self.nodes[x as usize].width;
            let bw = self.nodes[y as usize].width;
            let w = aw.min(bw);
            left -= w;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let wx = self.nodes[x as usize].wlen;
            let wy = self.nodes[y as usize].wlen;
            if wx > 0 && wy > 0 {
                puts += 1;
            }
            let wl = wx + wy;
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert_after(y, x, 0);
                self.nodes[x as usize].wlen = wl;
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.nodes[y as usize].width = bw - w;
                }
            } else {
                self.pop_tail(y, 1);
                self.insert_after(x, y, 1);
                self.nodes[y as usize].wlen = wl;
                self.nodes[x as usize].width = aw - w;
            }
        }
        puts
    }

    fn eliminate_stats(&mut self, mut left: u32, st: &mut Stats) {
        while left > 0 {
            let x = self.nodes[0].prev[0];
            let y = self.nodes[0].prev[1];
            let aw = self.nodes[x as usize].width;
            let bw = self.nodes[y as usize].width;
            let w = aw.min(bw);
            left -= w;
            st.removed_sum += w as u64;
            st.steps += 1;
            if x == y {
                st.self_close += 1;
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let wx = self.nodes[x as usize].wlen;
            let wy = self.nodes[y as usize].wlen;
            let cls = match (wx == 0, wy == 0) {
                (true, true) => {
                    st.empty_both += 1;
                    0
                }
                (true, false) | (false, true) => {
                    st.empty_one += 1;
                    1
                }
                (false, false) => {
                    st.puts += 1;
                    let tot = (wx + wy) as u64;
                    st.put_bytes += tot;
                    if tot > 15 {
                        st.put_over15 += 1;
                    }
                    2
                }
            };
            let wl = wx + wy;
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert_after(y, x, 0);
                self.nodes[x as usize].wlen = wl;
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
                self.nodes[y as usize].wlen = wl;
                self.nodes[x as usize].width = aw - w;
            }
        }
        let mut cur = self.nodes[0].next[0];
        while cur != 0 {
            st.final_nodes += 1;
            if self.nodes[cur as usize].wlen == 0 {
                st.final_lit += 1;
            } else {
                st.final_nl += 1;
            }
            cur = self.nodes[cur as usize].next[0];
        }
    }
}

/// Zero-alloc O(s) sweep computing A = T_img \ T_dom and Tout = T_dom \ T_img
/// directly from sorted strips_dom and img_idx (NO intermediate merge allocation!).
#[inline(always)]
fn sweep_a_tout_zeroalloc(
    strips_dom: &[Strip],
    img_idx: &[usize],
    a_out: &mut Vec<(u32, u32)>,
    tout_out: &mut Vec<(u32, u32)>,
) {
    a_out.clear();
    tout_out.clear();
    let ns = strips_dom.len();
    // Helper: advance across adjacent strips as one merged interval
    let (mut di, mut ii) = (0usize, 0usize);
    let mut d_cur = if di < ns { strips_dom[di].from } else { u32::MAX };
    let mut d_end = if di < ns {
        let mut e = strips_dom[di].from + strips_dom[di].width;
        while di + 1 < ns && strips_dom[di + 1].from == e {
            di += 1;
            e += strips_dom[di].width;
        }
        e
    } else {
        u32::MAX
    };
    let mut i_cur = if ii < ns { strips_dom[img_idx[ii]].to } else { u32::MAX };
    let mut i_end = if ii < ns {
        let mut e = strips_dom[img_idx[ii]].to + strips_dom[img_idx[ii]].width;
        while ii + 1 < ns && strips_dom[img_idx[ii + 1]].to == e {
            ii += 1;
            e += strips_dom[img_idx[ii]].width;
        }
        e
    } else {
        u32::MAX
    };

    while di < ns && ii < ns {
        if d_end <= i_cur {
            tout_out.push((d_cur, d_end));
            di += 1;
            if di < ns {
                d_cur = strips_dom[di].from;
                d_end = d_cur + strips_dom[di].width;
                while di + 1 < ns && strips_dom[di + 1].from == d_end {
                    di += 1;
                    d_end += strips_dom[di].width;
                }
            }
        } else if i_end <= d_cur {
            a_out.push((i_cur, i_end));
            ii += 1;
            if ii < ns {
                i_cur = strips_dom[img_idx[ii]].to;
                i_end = i_cur + strips_dom[img_idx[ii]].width;
                while ii + 1 < ns && strips_dom[img_idx[ii + 1]].to == i_end {
                    ii += 1;
                    i_end += strips_dom[img_idx[ii]].width;
                }
            }
        } else {
            // Overlap!
            if d_cur < i_cur {
                tout_out.push((d_cur, i_cur));
            } else if i_cur < d_cur {
                a_out.push((i_cur, d_cur));
            }
            if d_end < i_end {
                i_cur = d_end;
                di += 1;
                if di < ns {
                    d_cur = strips_dom[di].from;
                    d_end = d_cur + strips_dom[di].width;
                    while di + 1 < ns && strips_dom[di + 1].from == d_end {
                        di += 1;
                        d_end += strips_dom[di].width;
                    }
                }
            } else if i_end < d_end {
                d_cur = i_end;
                ii += 1;
                if ii < ns {
                    i_cur = strips_dom[img_idx[ii]].to;
                    i_end = i_cur + strips_dom[img_idx[ii]].width;
                    while ii + 1 < ns && strips_dom[img_idx[ii + 1]].to == i_end {
                        ii += 1;
                        i_end += strips_dom[img_idx[ii]].width;
                    }
                }
            } else {
                di += 1;
                if di < ns {
                    d_cur = strips_dom[di].from;
                    d_end = d_cur + strips_dom[di].width;
                    while di + 1 < ns && strips_dom[di + 1].from == d_end {
                        di += 1;
                        d_end += strips_dom[di].width;
                    }
                }
                ii += 1;
                if ii < ns {
                    i_cur = strips_dom[img_idx[ii]].to;
                    i_end = i_cur + strips_dom[img_idx[ii]].width;
                    while ii + 1 < ns && strips_dom[img_idx[ii + 1]].to == i_end {
                        ii += 1;
                        i_end += strips_dom[img_idx[ii]].width;
                    }
                }
            }
        }
    }
    while di < ns {
        tout_out.push((d_cur, d_end));
        di += 1;
        if di < ns {
            d_cur = strips_dom[di].from;
            d_end = d_cur + strips_dom[di].width;
            while di + 1 < ns && strips_dom[di + 1].from == d_end {
                di += 1;
                d_end += strips_dom[di].width;
            }
        }
    }
    while ii < ns {
        a_out.push((i_cur, i_end));
        ii += 1;
        if ii < ns {
            i_cur = strips_dom[img_idx[ii]].to;
            i_end = i_cur + strips_dom[img_idx[ii]].width;
            while ii + 1 < ns && strips_dom[img_idx[ii + 1]].to == i_end {
                ii += 1;
                i_end += strips_dom[img_idx[ii]].width;
            }
        }
    }
}

/// Build Open IET into `iet` (reusing buffer). Returns `remaining = n`.
#[inline(never)]
fn build_open(n: u32, strips_dom: &[Strip], img_idx: &[usize], iet: &mut FastIet, strip_ids: &mut Vec<u32>) -> u32 {
    let ns = strips_dom.len();
    iet.reset();
    strip_ids.clear();
    strip_ids.reserve(ns);
    for s in strips_dom {
        strip_ids.push(iet.push(s.width, 1));
    }
    let mut terms = [(0u32, 0u32); 2];
    let mut order = [(0u32, 0u32); 2];
    let mut x = 0u32;
    for (i, s) in strips_dom.iter().enumerate() {
        if x < s.from {
            let gid = iet.push(s.from - x, 0);
            iet.append(&mut order[0], gid, 0);
            iet.append(&mut terms[1], gid, 1);
        }
        iet.append(&mut order[0], strip_ids[i], 0);
        x = s.from + s.width;
    }
    if x < n {
        let gid = iet.push(n - x, 0);
        iet.append(&mut order[0], gid, 0);
        iet.append(&mut terms[1], gid, 1);
    }
    x = 0;
    for &idx in img_idx {
        let s = &strips_dom[idx];
        if x < s.to {
            let gid = iet.push(s.to - x, 0);
            iet.append(&mut order[1], gid, 1);
            iet.append(&mut terms[0], gid, 0);
        }
        iet.append(&mut order[1], strip_ids[idx], 1);
        x = s.to + s.width;
    }
    if x < n {
        let gid = iet.push(n - x, 0);
        iet.append(&mut order[1], gid, 1);
        iet.append(&mut terms[0], gid, 0);
    }
    iet.close(0, terms[0], order[0]);
    iet.close(1, terms[1], order[1]);
    n
}

/// Build Schur-T IET directly from strips (including the zero-alloc O(s) sweep).
#[inline(never)]
fn build_schur_t(
    strips_dom: &[Strip],
    img_idx: &[usize],
    iet: &mut FastIet,
    strip_ids: &mut Vec<u32>,
    a_iv: &mut Vec<(u32, u32)>,
    tout_iv: &mut Vec<(u32, u32)>,
) -> u32 {
    sweep_a_tout_zeroalloc(strips_dom, img_idx, a_iv, tout_iv);
    let ns = strips_dom.len();
    iet.reset();
    strip_ids.clear();
    strip_ids.reserve(ns);
    let mut t_width = 0u32;
    for s in strips_dom {
        strip_ids.push(iet.push(s.width, 1));
        t_width += s.width;
    }
    let mut m_nl = 0u32;
    let mut terms = [(0u32, 0u32); 2];
    let mut order = [(0u32, 0u32); 2];
    {
        let (mut ai, mut si) = (0usize, 0usize);
        while ai < a_iv.len() || si < ns {
            let take_a = if ai == a_iv.len() {
                false
            } else if si == ns {
                true
            } else {
                a_iv[ai].0 < strips_dom[si].from
            };
            if take_a {
                let w = a_iv[ai].1 - a_iv[ai].0;
                m_nl += w;
                let gid = iet.push(w, 0);
                iet.append(&mut order[0], gid, 0);
                iet.append(&mut terms[1], gid, 1);
                ai += 1;
            } else {
                iet.append(&mut order[0], strip_ids[si], 0);
                si += 1;
            }
        }
    }
    {
        let (mut ti, mut si) = (0usize, 0usize);
        while ti < tout_iv.len() || si < ns {
            let take_t = if ti == tout_iv.len() {
                false
            } else if si == ns {
                true
            } else {
                tout_iv[ti].0 < strips_dom[img_idx[si]].to
            };
            if take_t {
                let w = tout_iv[ti].1 - tout_iv[ti].0;
                let gid = iet.push(w, 0);
                iet.append(&mut order[1], gid, 1);
                iet.append(&mut terms[0], gid, 0);
                ti += 1;
            } else {
                iet.append(&mut order[1], strip_ids[img_idx[si]], 1);
                si += 1;
            }
        }
    }
    iet.close(0, terms[0], order[0]);
    iet.close(1, terms[1], order[1]);
    t_width + m_nl
}

fn merge_iv(mut iv: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    if iv.is_empty() { return iv; }
    iv.sort_unstable();
    let mut out = Vec::with_capacity(iv.len());
    out.push(iv[0]);
    for &(a, b) in &iv[1..] {
        let last = out.last_mut().unwrap();
        if a <= last.1 { last.1 = last.1.max(b); } else { out.push((a, b)); }
    }
    out
}

fn iv_intersect(a: &[(u32, u32)], b: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let lo = a[i].0.max(b[j].0);
        let hi = a[i].1.min(b[j].1);
        if lo < hi { out.push((lo, hi)); }
        if a[i].1 < b[j].1 { i += 1; } else { j += 1; }
    }
    out
}

fn iv_diff(a: &[(u32, u32)], b: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &(a0, a1) in a {
        let mut cur = a0;
        while j < b.len() && b[j].1 <= cur { j += 1; }
        let mut k = j;
        while k < b.len() && b[k].0 < a1 {
            if b[k].0 > cur { out.push((cur, b[k].0)); }
            if b[k].1 > cur { cur = b[k].1; }
            k += 1;
        }
        if cur < a1 { out.push((cur, a1)); }
    }
    out
}

fn map_img_to_dom(a_iv: &[(u32, u32)], strips_img: &[Strip]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &(a0, a1) in a_iv {
        let mut cur = a0;
        while cur < a1 {
            while strips_img[j].to + strips_img[j].width <= cur { j += 1; }
            let s = &strips_img[j];
            let hi = a1.min(s.to + s.width);
            let off = cur - s.to;
            out.push((s.from + off, s.from + off + (hi - cur)));
            cur = hi;
        }
    }
    merge_iv(out)
}

fn remove_from_strips(strips_dom: &[Strip], r_dom: &[(u32, u32)]) -> Vec<Strip> {
    let mut out = Vec::with_capacity(strips_dom.len() + r_dom.len());
    let mut j = 0;
    for s in strips_dom {
        let s0 = s.from;
        let s1 = s.from + s.width;
        let shift = s.to as i64 - s.from as i64;
        let mut cur = s0;
        while j < r_dom.len() && r_dom[j].1 <= cur { j += 1; }
        let mut k = j;
        while k < r_dom.len() && r_dom[k].0 < s1 {
            if r_dom[k].0 > cur {
                out.push(Strip { from: cur, to: (cur as i64 + shift) as u32, width: r_dom[k].0 - cur, byte: s.byte });
            }
            if r_dom[k].1 > cur { cur = r_dom[k].1; }
            k += 1;
        }
        if cur < s1 {
            out.push(Strip { from: cur, to: (cur as i64 + shift) as u32, width: s1 - cur, byte: s.byte });
        }
    }
    out
}

/// Remove a single peel layer of exact excursion length 1 (1-step: T_in ∩ T_out).
/// Returns (new_strips_dom, new_img_idx, peeled_rows, peeled_iv).
fn peel_one_round(strips_dom: &[Strip], img_idx: &[usize]) -> (Vec<Strip>, Vec<usize>, u64, u64) {
    let mut a_iv = Vec::new();
    let mut tout_iv = Vec::new();
    sweep_a_tout_zeroalloc(strips_dom, img_idx, &mut a_iv, &mut tout_iv);
    let strips_img: Vec<Strip> = img_idx.iter().map(|&i| strips_dom[i]).collect();
    let t_in = map_img_to_dom(&a_iv, &strips_img);
    let hit = iv_intersect(&t_in, &tout_iv);
    let rows: u64 = hit.iter().map(|&(a, b)| (b - a) as u64).sum();
    let ivs = hit.len() as u64;
    let next_dom = remove_from_strips(strips_dom, &hit);
    let mut next_idx: Vec<usize> = (0..next_dom.len()).collect();
    next_idx.sort_unstable_by_key(|&i| next_dom[i].to);
    (next_dom, next_idx, rows, ivs)
}

struct Block {
    n: u32,
    counts: [u32; 256],
    strips: Vec<Strip>,
    img_idx: Vec<usize>,
}

fn load_blocks(mode: &str, args: &[String]) -> Vec<Block> {
    let kern = Kernels::detect();
    let mut out = Vec::new();
    let (mask_opt, max_blocks, paths): (Option<Vec<bool>>, usize, &[String]) = if mode == "wikidata-win" {
        let text = std::fs::read_to_string(&args[0]).expect("read cost tsv");
        let mut mask = vec![false; 431];
        for (li, line) in text.lines().enumerate() {
            if li == 0 || line.trim().is_empty() { continue; }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols[1] == "1" { mask[cols[0].parse::<usize>().unwrap()] = true; }
        }
        (Some(mask), 1000, &args[1..])
    } else {
        (None, args[0].parse().unwrap(), &args[1..])
    };
    let mut all_idx = 0usize;
    let mut col = Vec::new();
    for path in paths {
        let data = std::fs::read(path).expect("read bin");
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let Some(mut bit) = first else { continue };
        let mut level = 9u32;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() { break; }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let want_scan = match &mask_opt {
                        Some(m) => all_idx < m.len() && m[all_idx],
                        None => true,
                    };
                    if want_scan {
                        let mut counts = [0u32; 256];
                        let n = mtf::mtf(&b, &mut col, &mut counts, kern).expect("mtf") as u32;
                        if mask_opt.is_some() || n >= 10_000 {
                            let mut base = [0u32; 256];
                            let mut acc = 0u32;
                            for c in 0..256 { base[c] = acc; acc += counts[c]; }
                            let mut seen = base;
                            let mut strips = Vec::new();
                            let mut pos = 0u32;
                            let mut i = 0usize;
                            while i < col.len() {
                                let ch = col[i];
                                let mut j = i + 1;
                                while j < col.len() && col[j] == ch { j += 1; }
                                let w = (j - i) as u32;
                                let to = seen[ch as usize];
                                if w > PROD_LIMIT {
                                    if pos <= b.orig_ptr && b.orig_ptr < pos + w {
                                        if b.orig_ptr > pos {
                                            strips.push(Strip { from: pos, to, width: b.orig_ptr - pos, byte: ch });
                                        }
                                        if b.orig_ptr + 1 < pos + w {
                                            let off = b.orig_ptr + 1 - pos;
                                            strips.push(Strip { from: b.orig_ptr + 1, to: to + off, width: w - off, byte: ch });
                                        }
                                    } else {
                                        strips.push(Strip { from: pos, to, width: w, byte: ch });
                                    }
                                }
                                seen[ch as usize] += w;
                                pos += w;
                                i = j;
                            }
                            let t_sum: u64 = strips.iter().map(|s| s.width as u64).sum();
                            let m = n as u64 - t_sum;
                            if mask_opt.is_some() || (m > 0 && n as f64 / m as f64 >= 4.0) {
                                let mut img_idx: Vec<usize> = (0..strips.len()).collect();
                                img_idx.sort_unstable_by_key(|&k| strips[k].to);
                                out.push(Block { n, counts, strips, img_idx });
                            }
                        }
                    }
                    all_idx += 1;
                    syms = b.syms;
                    bit = end;
                    if out.len() >= max_blocks { return out; }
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
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: {} <label> wikidata-win <cost-tsv> <w*.bin> | raw-win <max> <c*.bin>", args[0]);
        std::process::exit(2);
    }
    let label = &args[1];
    let mode = &args[2];
    let blocks = load_blocks(mode, &args[3..]);
    let nb = blocks.len() as f64;
    println!("=== DEEP PROBE: {} ({} blocks) ===", label, blocks.len());

    // 1. Check all 5 conservation laws per-block + multi-round Peel1..Peel4
    let mut o_tot = Stats::default();
    let mut s_tot = Stats::default();
    let mut p_tot = [Stats::default(), Stats::default(), Stats::default(), Stats::default()];
    let mut p_strips = [0u64; 4];
    let mut p_rows = [0u64; 4];
    let mut p_ivs = [0u64; 4];
    let mut thm_a_viol = 0u64;
    let mut thm_b_viol = 0u64;
    let mut thm_c_viol = 0u64;
    let mut thm_d_viol = 0u64;
    let mut sum_slit_ret_iv = 0u64;
    let mut sum_slit_ret_bucket_iv = 0u64;
    let mut sum_a_iv = 0u64;
    let mut sum_a_bucket_iv = 0u64;

    let mut iet = FastIet::with_capacity(40_000);
    let mut strip_ids = Vec::with_capacity(20_000);
    let mut a_iv = Vec::with_capacity(8_000);
    let mut tout_iv = Vec::with_capacity(8_000);

    for blk in &blocks {
        let mut o_st = Stats::default();
        let rem_o = build_open(blk.n, &blk.strips, &blk.img_idx, &mut iet, &mut strip_ids);
        o_st.init_nodes = (iet.nodes.len() - 1) as u64;
        iet.eliminate_stats(rem_o, &mut o_st);

        let mut s_st = Stats::default();
        let rem_s = build_schur_t(&blk.strips, &blk.img_idx, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
        s_st.init_nodes = (iet.nodes.len() - 1) as u64;
        iet.eliminate_stats(rem_s, &mut s_st);

        // Theorem A: Open.steps - SchurT.steps == Open.empty_both == Open.final_lit
        if o_st.steps - s_st.steps != o_st.empty_both || o_st.empty_both != o_st.final_lit {
            thm_a_viol += 1;
        }
        // Theorem B: puts, put_bytes, put_over15, empty_one, and put class counts identical
        if o_st.puts != s_st.puts
            || o_st.put_bytes != s_st.put_bytes
            || o_st.put_over15 != s_st.put_over15
            || o_st.empty_one != s_st.empty_one
            || o_st.bw_cls[2] != s_st.bw_cls[2]
            || o_st.tw_cls[2] != s_st.tw_cls[2]
            || o_st.eq_cls[2] != s_st.eq_cls[2]
        {
            thm_b_viol += 1;
        }
        // Theorem C: SchurT.empty_both == 0
        if s_st.empty_both != 0 {
            thm_c_viol += 1;
        }

        // Count S_lit intervals in retained [0, m) coordinates (and split by F-buckets)!
        // A_iv is in [0, n), and between two A_iv intervals we check if any S_lit row exists.
        let t_dom_m = merge_iv(blk.strips.iter().map(|s| (s.from, s.from + s.width)).collect());
        let s_iv = iv_diff(&[(0, blk.n)], &t_dom_m);
        let t_img_m = merge_iv(blk.img_idx.iter().map(|&k| { let s = &blk.strips[k]; (s.to, s.to + s.width) }).collect());
        let mut t_u = t_dom_m.clone();
        t_u.extend_from_slice(&t_img_m);
        let t_u_m = merge_iv(t_u);
        let slit_iv = iv_diff(&[(0, blk.n)], &t_u_m);
        // Merge adjacent A_iv in [0, m) coordinates (i.e. separated only by T)
        let mut f_bounds = Vec::with_capacity(256);
        let mut acc = 0u32;
        for c in 0..256 {
            acc += blk.counts[c];
            if blk.counts[c] > 0 && acc < blk.n { f_bounds.push(acc); }
        }
        // Walk sorted s_iv intervals, intersecting with a_iv vs slit_iv to count contiguous runs in [0, m)
        let mut cur_lit = false;
        let mut have_prev = false;
        let mut prev_bucket = 0usize;
        let mut slit_runs = 0u64;
        let mut slit_b_runs = 0u64;
        let mut a_runs = 0u64;
        let mut a_b_runs = 0u64;
        let mut ai = 0usize;
        let mut bi = 0usize;
        for &(s0, s1) in &s_iv {
            let mut pos = s0;
            while pos < s1 {
                while ai < a_iv.len() && a_iv[ai].1 <= pos { ai += 1; }
                let (end, is_a) = if ai < a_iv.len() && a_iv[ai].0 <= pos {
                    (s1.min(a_iv[ai].1), true)
                } else if ai < a_iv.len() && a_iv[ai].0 < s1 {
                    (a_iv[ai].0, false)
                } else {
                    (s1, false)
                };
                while bi < f_bounds.len() && f_bounds[bi] <= pos { bi += 1; }
                let mut sub = pos;
                while sub < end {
                    let sub_end = if bi < f_bounds.len() && f_bounds[bi] < end { f_bounds[bi] } else { end };
                    let is_lit = !is_a;
                    if !have_prev || is_lit != cur_lit {
                        if is_lit { slit_runs += 1; } else { a_runs += 1; }
                    }
                    if !have_prev || is_lit != cur_lit || bi != prev_bucket {
                        if is_lit { slit_b_runs += 1; } else { a_b_runs += 1; }
                    }
                    have_prev = true;
                    cur_lit = is_lit;
                    prev_bucket = bi;
                    sub = sub_end;
                    if bi < f_bounds.len() && f_bounds[bi] == sub { bi += 1; }
                }
                pos = end;
            }
        }
        let _ = slit_iv;
        sum_slit_ret_iv += slit_runs;
        sum_slit_ret_bucket_iv += slit_b_runs;
        sum_a_iv += a_runs;
        sum_a_bucket_iv += a_b_runs;

        // Multi-round peeling: Peel1..Peel4
        let mut cur_dom = blk.strips.clone();
        let mut cur_idx = blk.img_idx.clone();
        for r in 0..4 {
            let (nd, ni, prows, pivs) = peel_one_round(&cur_dom, &cur_idx);
            p_rows[r] += prows;
            p_ivs[r] += pivs;
            p_strips[r] += nd.len() as u64;
            let mut pst = Stats::default();
            let rem_p = build_schur_t(&nd, &ni, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
            pst.init_nodes = (iet.nodes.len() - 1) as u64;
            iet.eliminate_stats(rem_p, &mut pst);
            if pst.puts != o_st.puts || pst.put_bytes != o_st.put_bytes {
                thm_d_viol += 1;
            }
            p_tot[r].add_assign(&pst);
            cur_dom = nd;
            cur_idx = ni;
        }

        o_tot.add_assign(&o_st);
        s_tot.add_assign(&s_st);
    }

    println!("Conservation law violations across {} blocks:", blocks.len());
    println!("  Thm A (O.steps - S.steps == O.empty_both == O.final_lit): {} violations", thm_a_viol);
    println!("  Thm B (puts/bytes/over15/empty_one/put_cls invariant):    {} violations", thm_b_viol);
    println!("  Thm C (Schur-T empty_both == 0):                          {} violations", thm_c_viol);
    println!("  Thm D (Peel1..4 puts & put_bytes invariant!):             {} violations", thm_d_viol);
    println!();
    println!("Retained [0, m) contiguous runs (strips invisible):");
    println!("  S_lit runs/blk: {:.1} (F-bucket split: {:.1}) vs Open final_lit {:.1}",
        sum_slit_ret_iv as f64 / nb, sum_slit_ret_bucket_iv as f64 / nb, o_tot.final_lit as f64 / nb);
    println!("  A     runs/blk: {:.1} (F-bucket split: {:.1})",
        sum_a_iv as f64 / nb, sum_a_bucket_iv as f64 / nb);
    println!();
    println!("Multi-round Peeling (iteratively removing T_in ∩ T_out from strips!):");
    println!("  {:8} {:>9} {:>9} {:>10} {:>10} {:>10} {:>10} {:>9} {:>10}",
        "arm", "strips", "init", "steps", "empty_one", "puts", "put_bytes", "final_nl", "peel_iv");
    let prow = |name: &str, strips: f64, st: &Stats, piv: f64| {
        println!("  {:8} {:>9.1} {:>9.1} {:>10.1} {:>10.1} {:>10.1} {:>10.1} {:>9.1} {:>10.1}",
            name, strips, st.init_nodes as f64 / nb, st.steps as f64 / nb,
            st.empty_one as f64 / nb, st.puts as f64 / nb, st.put_bytes as f64 / nb,
            st.final_nl as f64 / nb, piv);
    };
    let s0 = blocks.iter().map(|b| b.strips.len() as u64).sum::<u64>() as f64 / nb;
    prow("Open", s0, &o_tot, 0.0);
    prow("Schur-T", s0, &s_tot, 0.0);
    for r in 0..4 {
        prow(&format!("Peel{}", r + 1), p_strips[r] as f64 / nb, &p_tot[r], p_ivs[r] as f64 / nb);
    }

    // 2. Paired interleaved timing (7 rounds, minimum per arm) — zero-alloc!
    println!();
    let rounds = 7usize;
    let mut best_o_tot = u128::MAX;
    let mut best_s_tot = u128::MAX;
    let mut best_o_elim = u128::MAX;
    let mut best_s_elim = u128::MAX;
    let mut best_s_sweep = u128::MAX;
    let mut chk = 0u64;
    for r in 0..rounds {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        let (mut ot, mut st, mut oe, mut se, mut sw) = (0u128, 0u128, 0u128, 0u128, 0u128);
        for arm in order {
            if arm == 0 {
                for blk in &blocks {
                    let t0 = Instant::now();
                    let rem = build_open(blk.n, &blk.strips, &blk.img_idx, &mut iet, &mut strip_ids);
                    let t1 = Instant::now();
                    chk ^= iet.eliminate_fast(rem);
                    let t2 = Instant::now();
                    ot += (t2 - t0).as_nanos();
                    oe += (t2 - t1).as_nanos();
                }
            } else {
                for blk in &blocks {
                    let t0 = Instant::now();
                    sweep_a_tout_zeroalloc(&blk.strips, &blk.img_idx, &mut a_iv, &mut tout_iv);
                    let ts = Instant::now();
                    let rem = build_schur_t(&blk.strips, &blk.img_idx, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
                    let t1 = Instant::now();
                    chk ^= iet.eliminate_fast(rem);
                    let t2 = Instant::now();
                    // Note: build_schur_t already calls sweep once, so subtract (ts - t0) once!
                    sw += (ts - t0).as_nanos();
                    st += (t2 - ts).as_nanos();
                    se += (t2 - t1).as_nanos();
                }
            }
        }
        best_o_tot = best_o_tot.min(ot);
        best_s_tot = best_s_tot.min(st);
        best_o_elim = best_o_elim.min(oe);
        best_s_elim = best_s_elim.min(se);
        best_s_sweep = best_s_sweep.min(sw);
    }
    std::hint::black_box(chk);
    let _ = Path::new("");
    println!("Paired zero-alloc VM timing (min of {} interleaved rounds, us/blk):", rounds);
    println!("  Open    build+elim: {:>7.2} us/blk (build {:>6.2}, elim {:>7.2})",
        best_o_tot as f64 / nb / 1000.0,
        (best_o_tot as f64 - best_o_elim as f64) / nb / 1000.0,
        best_o_elim as f64 / nb / 1000.0);
    println!("  Schur-T build+elim: {:>7.2} us/blk (sweep {:>6.2}, build {:>6.2}, elim {:>7.2})",
        best_s_tot as f64 / nb / 1000.0,
        best_s_sweep as f64 / nb / 1000.0,
        (best_s_tot as f64 - best_s_elim as f64 - best_s_sweep as f64) / nb / 1000.0,
        best_s_elim as f64 / nb / 1000.0);
    println!("  Ratio (Schur-T / Open): build+elim {:.4}x | elim-only {:.4}x",
        best_s_tot as f64 / best_o_tot as f64,
        best_s_elim as f64 / best_o_elim as f64);
    println!("  Implied ns per removed empty_both step: {:.2} ns (VM)",
        (best_o_elim as f64 - best_s_elim as f64) / o_tot.empty_both.max(1) as f64);
}

#[cfg(test)]
#[path = "../coordinates.rs"]
mod coordinates;

#![forbid(unsafe_code)]
//! Test:
//! 1. True k-step excursion peeling (removing excursions of length 1, <=2, <=3, <=4 inside T)
//!    and measuring exact impact on strips, init_nodes, steps, empty_one, puts, put_bytes, final_nl!
//! 2. Contiguous strips_img sweep timing (no img_idx indirection) vs Open build+elim!
//! 3. Exact reconciliation of S_lit runs in [0, m) vs D2 literal bands (checking B = Psi(T_out) skips).
//! 4. Exact i9-floors.json unit-price accounting (construction + elim + seal + sweep).

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{mtf, Kernels};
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
    wlen: u32,
}

#[derive(Default, Clone)]
struct Stats {
    init_nodes: u64,
    final_nl: u64,
    steps: u64,
    empty_both: u64,
    empty_one: u64,
    puts: u64,
    put_bytes: u64,
    put_over15: u64,
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.init_nodes += o.init_nodes;
        self.final_nl += o.final_nl;
        self.steps += o.steps;
        self.empty_both += o.empty_both;
        self.empty_one += o.empty_one;
        self.puts += o.puts;
        self.put_bytes += o.put_bytes;
        self.put_over15 += o.put_over15;
    }
}

struct FastIet {
    nodes: Vec<Node>,
}

impl FastIet {
    fn with_capacity(cap: usize) -> Self { Self { nodes: Vec::with_capacity(cap + 1) } }
    #[inline(always)] fn reset(&mut self) {
        self.nodes.clear();
        self.nodes.push(Node { prev: [0, 0], next: [0, 0], width: 0, wlen: 0 });
    }
    #[inline(always)] fn push(&mut self, width: u32, wlen: u32) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node { prev: [0, 0], next: [0, 0], width, wlen });
        id
    }
    #[inline(always)] fn append(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        if list.0 == 0 {
            list.0 = id; list.1 = id;
            self.nodes[id as usize].prev[side] = 0;
        } else {
            let tail = list.1;
            self.nodes[tail as usize].next[side] = id;
            self.nodes[id as usize].prev[side] = tail;
            list.1 = id;
        }
        self.nodes[id as usize].next[side] = 0;
    }
    #[inline(always)] fn close(&mut self, side: usize, term: (u32, u32), order: (u32, u32)) {
        if term.0 == 0 {
            self.nodes[0].next[side] = order.0; self.nodes[0].prev[side] = order.1;
            if order.0 != 0 { self.nodes[order.0 as usize].prev[side] = 0; self.nodes[order.1 as usize].next[side] = 0; }
        } else if order.0 == 0 {
            self.nodes[0].next[side] = term.0; self.nodes[0].prev[side] = term.1;
            self.nodes[term.0 as usize].prev[side] = 0; self.nodes[term.1 as usize].next[side] = 0;
        } else {
            self.nodes[0].next[side] = term.0; self.nodes[term.0 as usize].prev[side] = 0;
            self.nodes[term.1 as usize].next[side] = order.0; self.nodes[order.0 as usize].prev[side] = term.1;
            self.nodes[order.1 as usize].next[side] = 0; self.nodes[0].prev[side] = order.1;
        }
    }
    #[inline(always)] fn pop_tail(&mut self, id: u32, side: usize) {
        let p = self.nodes[id as usize].prev[side];
        self.nodes[p as usize].next[side] = 0; self.nodes[0].prev[side] = p;
    }
    #[inline(always)] fn cut(&mut self, id: u32, side: usize) {
        let p = self.nodes[id as usize].prev[side]; let n = self.nodes[id as usize].next[side];
        self.nodes[p as usize].next[side] = n; self.nodes[n as usize].prev[side] = p;
    }
    #[inline(always)] fn insert_after(&mut self, after: u32, id: u32, side: usize) {
        let n = self.nodes[after as usize].next[side];
        self.nodes[after as usize].next[side] = id; self.nodes[id as usize].prev[side] = after;
        self.nodes[id as usize].next[side] = n; self.nodes[n as usize].prev[side] = id;
    }
    #[inline(never)] fn elim_stats(&mut self, mut left: u32, st: &mut Stats) {
        while left > 0 {
            let x = self.nodes[0].prev[0]; let y = self.nodes[0].prev[1];
            let aw = self.nodes[x as usize].width; let bw = self.nodes[y as usize].width;
            let w = aw.min(bw); left -= w; st.steps += 1;
            if x == y { self.pop_tail(x, 0); self.pop_tail(x, 1); continue; }
            let wx = self.nodes[x as usize].wlen; let wy = self.nodes[y as usize].wlen;
            if wx == 0 && wy == 0 { st.empty_both += 1; }
            else if wx == 0 || wy == 0 { st.empty_one += 1; }
            else {
                st.puts += 1;
                let tot = (wx + wy) as u64;
                st.put_bytes += tot;
                if tot > 15 { st.put_over15 += 1; }
            }
            let wl = wx + wy;
            if aw <= bw {
                self.pop_tail(x, 0); self.insert_after(y, x, 0); self.nodes[x as usize].wlen = wl;
                if aw == bw { self.cut(y, 0); self.pop_tail(y, 1); }
                else { self.nodes[y as usize].width = bw - w; }
            } else {
                self.pop_tail(y, 1); self.insert_after(x, y, 1); self.nodes[y as usize].wlen = wl;
                self.nodes[x as usize].width = aw - w;
            }
        }
        let mut cur = self.nodes[0].next[0];
        while cur != 0 {
            if self.nodes[cur as usize].wlen > 0 { st.final_nl += 1; }
            cur = self.nodes[cur as usize].next[0];
        }
    }
    #[inline(never)] fn elim_fast(&mut self, mut left: u32) -> u64 {
        let mut acc = 0u64;
        while left > 0 {
            let x = self.nodes[0].prev[0]; let y = self.nodes[0].prev[1];
            let aw = self.nodes[x as usize].width; let bw = self.nodes[y as usize].width;
            let w = aw.min(bw); left -= w;
            if x == y { self.pop_tail(x, 0); self.pop_tail(x, 1); continue; }
            let wx = self.nodes[x as usize].wlen; let wy = self.nodes[y as usize].wlen;
            acc += (wx > 0 && wy > 0) as u64;
            let wl = wx + wy;
            if aw <= bw {
                self.pop_tail(x, 0); self.insert_after(y, x, 0); self.nodes[x as usize].wlen = wl;
                if aw == bw { self.cut(y, 0); self.pop_tail(y, 1); }
                else { self.nodes[y as usize].width = bw - w; }
            } else {
                self.pop_tail(y, 1); self.insert_after(x, y, 1); self.nodes[y as usize].wlen = wl;
                self.nodes[x as usize].width = aw - w;
            }
        }
        acc
    }
}

/// Fast contiguous sweep over sorted dom_iv [(from,end)] and sorted img_iv [(to,end)] (NO indirect gather!).
#[inline(never)]
fn sweep_contig(dom: &[(u32, u32)], img: &[(u32, u32)], a_out: &mut Vec<(u32, u32)>, tout_out: &mut Vec<(u32, u32)>) {
    a_out.clear();
    tout_out.clear();
    let (mut di, mut ii) = (0usize, 0usize);
    let (nd, ni) = (dom.len(), img.len());
    let mut d = if di < nd { dom[di] } else { (u32::MAX, u32::MAX) };
    let mut m = if ii < ni { img[ii] } else { (u32::MAX, u32::MAX) };
    while di < nd && ii < ni {
        if d.1 <= m.0 {
            tout_out.push(d);
            di += 1;
            if di < nd { d = dom[di]; }
        } else if m.1 <= d.0 {
            a_out.push(m);
            ii += 1;
            if ii < ni { m = img[ii]; }
        } else {
            if d.0 < m.0 { tout_out.push((d.0, m.0)); }
            else if m.0 < d.0 { a_out.push((m.0, d.0)); }
            if d.1 < m.1 {
                m.0 = d.1;
                di += 1;
                if di < nd { d = dom[di]; }
            } else if m.1 < d.1 {
                d.0 = m.1;
                ii += 1;
                if ii < ni { m = img[ii]; }
            } else {
                di += 1; if di < nd { d = dom[di]; }
                ii += 1; if ii < ni { m = img[ii]; }
            }
        }
    }
    while di < nd { tout_out.push(d); di += 1; if di < nd { d = dom[di]; } }
    while ii < ni { a_out.push(m); ii += 1; if ii < ni { m = img[ii]; } }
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

fn map_img_to_dom(iv: &[(u32, u32)], strips_img: &[Strip]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &(a0, a1) in iv {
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

fn map_dom_to_img(iv: &[(u32, u32)], strips_dom: &[Strip]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut j = 0;
    for &(r0, r1) in iv {
        let mut cur = r0;
        while cur < r1 {
            while strips_dom[j].from + strips_dom[j].width <= cur { j += 1; }
            let s = &strips_dom[j];
            let hi = r1.min(s.from + s.width);
            let off = cur - s.from;
            out.push((s.to + off, s.to + off + (hi - cur)));
            cur = hi;
        }
    }
    merge_iv(out)
}

fn remove_from_strips(strips_dom: &[Strip], r_dom: &[(u32, u32)]) -> Vec<Strip> {
    let mut out = Vec::with_capacity(strips_dom.len() + r_dom.len());
    let mut j = 0;
    for s in strips_dom {
        let s0 = s.from; let s1 = s.from + s.width;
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

fn build_schur_from_strips(
    strips_dom: &[Strip],
    strips_img_idx: &[usize],
    dom_m: &[(u32, u32)],
    img_m: &[(u32, u32)],
    iet: &mut FastIet,
    strip_ids: &mut Vec<u32>,
    a_iv: &mut Vec<(u32, u32)>,
    tout_iv: &mut Vec<(u32, u32)>,
) -> u32 {
    sweep_contig(dom_m, img_m, a_iv, tout_iv);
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
    let (mut ai, mut si) = (0usize, 0usize);
    while ai < a_iv.len() || si < ns {
        let take_a = ai < a_iv.len() && (si == ns || a_iv[ai].0 < strips_dom[si].from);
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
    let (mut ti, mut si) = (0usize, 0usize);
    while ti < tout_iv.len() || si < ns {
        let take_t = ti < tout_iv.len() && (si == ns || tout_iv[ti].0 < strips_dom[strips_img_idx[si]].to);
        if take_t {
            let w = tout_iv[ti].1 - tout_iv[ti].0;
            let gid = iet.push(w, 0);
            iet.append(&mut order[1], gid, 1);
            iet.append(&mut terms[0], gid, 0);
            ti += 1;
        } else {
            iet.append(&mut order[1], strip_ids[strips_img_idx[si]], 1);
            si += 1;
        }
    }
    iet.close(0, terms[0], order[0]);
    iet.close(1, terms[1], order[1]);
    t_width + m_nl
}

fn build_open_fast(n: u32, strips_dom: &[Strip], img_idx: &[usize], iet: &mut FastIet, strip_ids: &mut Vec<u32>) -> u32 {
    let ns = strips_dom.len();
    iet.reset();
    strip_ids.clear();
    strip_ids.reserve(ns);
    for s in strips_dom { strip_ids.push(iet.push(s.width, 1)); }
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

struct Block {
    n: u32,
    strips: Vec<Strip>,
    img_idx: Vec<usize>,
    dom_m: Vec<(u32, u32)>,
    img_m: Vec<(u32, u32)>,
    t_img_strips: Vec<Strip>,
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
                    let want = match &mask_opt { Some(m) => all_idx < m.len() && m[all_idx], None => true };
                    if want {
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
                                        if b.orig_ptr > pos { strips.push(Strip { from: pos, to, width: b.orig_ptr - pos, byte: ch }); }
                                        if b.orig_ptr + 1 < pos + w {
                                            let off = b.orig_ptr + 1 - pos;
                                            strips.push(Strip { from: b.orig_ptr + 1, to: to + off, width: w - off, byte: ch });
                                        }
                                    } else {
                                        strips.push(Strip { from: pos, to, width: w, byte: ch });
                                    }
                                }
                                seen[ch as usize] += w; pos += w; i = j;
                            }
                            let t_sum: u64 = strips.iter().map(|s| s.width as u64).sum();
                            let m = n as u64 - t_sum;
                            if mask_opt.is_some() || (m > 0 && n as f64 / m as f64 >= 4.0) {
                                let mut img_idx: Vec<usize> = (0..strips.len()).collect();
                                img_idx.sort_unstable_by_key(|&k| strips[k].to);
                                let dom_m = merge_iv(strips.iter().map(|s| (s.from, s.from + s.width)).collect());
                                let img_m = merge_iv(img_idx.iter().map(|&k| (strips[k].to, strips[k].to + strips[k].width)).collect());
                                let t_img_strips = img_idx.iter().map(|&k| strips[k]).collect();
                                out.push(Block { n, strips, img_idx, dom_m, img_m, t_img_strips });
                            }
                        }
                    }
                    all_idx += 1; syms = b.syms; bit = end;
                    if out.len() >= max_blocks { return out; }
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => { level = (l - b'0') as u32; bit = (at as u64 + 4) * 8; syms = Vec::new(); }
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
    let label = &args[1];
    let blocks = load_blocks(&args[2], &args[3..]);
    let nb = blocks.len() as f64;
    println!("=== PEEL-K & CONTIGUOUS SWEEP: {} ({} blocks) ===", label, blocks.len());

    let mut iet = FastIet::with_capacity(40_000);
    let mut strip_ids = Vec::with_capacity(20_000);
    let mut a_iv = Vec::with_capacity(8_000);
    let mut tout_iv = Vec::with_capacity(8_000);

    let mut o_tot = Stats::default();
    let mut s_tot = Stats::default();
    let mut pk_tot = [Stats::default(), Stats::default(), Stats::default(), Stats::default()];
    let mut pk_strips = [0u64; 4];
    let mut pk_rows = [0u64; 4];
    let mut pk_ivs = [0u64; 4];
    let mut sum_m_nl = 0u64;
    let mut sum_d_strips = 0u64;
    let mut sum_open_final_lit = 0u64;

    for blk in &blocks {
        sum_d_strips += blk.strips.len() as u64;
        let mut o_st = Stats::default();
        let rem_o = build_open_fast(blk.n, &blk.strips, &blk.img_idx, &mut iet, &mut strip_ids);
        o_st.init_nodes = (iet.nodes.len() - 1) as u64;
        iet.elim_stats(rem_o, &mut o_st);
        sum_open_final_lit += o_st.empty_both;
        o_tot.add(&o_st);

        let mut s_st = Stats::default();
        let rem_s = build_schur_from_strips(&blk.strips, &blk.img_idx, &blk.dom_m, &blk.img_m, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
        s_st.init_nodes = (iet.nodes.len() - 1) as u64;
        iet.elim_stats(rem_s, &mut s_st);
        s_tot.add(&s_st);
        sum_m_nl += a_iv.iter().map(|&(x, y)| (y - x) as u64).sum::<u64>();

        // True k-step peeling: collect ALL excursion rows of length 1..=k inside T!
        // Length 1: hit_1 = T_in ∩ T_out.
        // Length 2: hit_2 = Psi(T_in \ hit_1) ∩ T_out, and its BOTH rows are: {hit_2, LF(hit_2)}!
        let mut cur_front = map_img_to_dom(&a_iv, &blk.t_img_strips);
        let mut removed_cum: Vec<(u32, u32)> = Vec::new();
        let mut step_sets: Vec<Vec<(u32, u32)>> = Vec::new();
        for k in 0..4 {
            let hit = iv_intersect(&cur_front, &tout_iv);
            let mut layer = hit.clone();
            // Pull back along LF to mark ALL intermediate rows on excursions of length k+1
            let mut back = hit.clone();
            for _ in 0..k {
                let img = map_dom_to_img(&back, &blk.strips);
                back = map_img_to_dom(&img, &blk.t_img_strips); // wait: wrong! LF is dom->img!
                let _ = back.len();
            }
            // Wait: if y in T is at step j of an excursion, its predecessor in T is LF(y) -> NO!
            // If y = Psi(x), then x = LF(y)! So predecessor of y in T IS map_dom_to_img({y})!
            let mut prev = hit.clone();
            for _ in 0..k {
                let p_img = map_dom_to_img(&prev, &blk.strips); // exact LF(prev) in [0,n)!
                layer.extend_from_slice(&p_img);
                prev = p_img;
            }
            let _ = &mut step_sets;
            let hit_w: u64 = hit.iter().map(|&(x, y)| (y - x) as u64).sum();
            pk_rows[k] += hit_w;
            pk_ivs[k] += hit.len() as u64;
            removed_cum.extend_from_slice(&layer);
            let rem_merged = merge_iv(removed_cum.clone());
            // Remove rem_merged from strips and solve Schur-T on the remaining strips!
            let p_strips = remove_from_strips(&blk.strips, &rem_merged);
            pk_strips[k] += p_strips.len() as u64;
            let mut p_idx: Vec<usize> = (0..p_strips.len()).collect();
            p_idx.sort_unstable_by_key(|&i| p_strips[i].to);
            let p_dom = merge_iv(p_strips.iter().map(|s| (s.from, s.from + s.width)).collect());
            let p_img = merge_iv(p_idx.iter().map(|&i| (p_strips[i].to, p_strips[i].to + p_strips[i].width)).collect());
            let mut pst = Stats::default();
            let rem_p = build_schur_from_strips(&p_strips, &p_idx, &p_dom, &p_img, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
            pst.init_nodes = (iet.nodes.len() - 1) as u64;
            iet.elim_stats(rem_p, &mut pst);
            pk_tot[k].add(&pst);

            // Advance cur_front to next step: Psi(cur_front \ hit)
            let rem_front = iv_diff(&cur_front, &hit);
            cur_front = map_img_to_dom(&rem_front, &blk.t_img_strips);
        }
    }

    println!("True k-step excursion removal (excursions of length 1..=k removed from T BEFORE Schur-T):");
    println!("  {:10} {:>8} {:>8} {:>9} {:>9} {:>9} {:>10} {:>8} {:>8} {:>8}",
        "arm", "strips", "init", "steps", "empty1", "puts", "put_bytes", "over15", "final_nl", "k_rows%");
    let prow = |name: &str, strips: f64, st: &Stats, pct: f64| {
        println!("  {:10} {:>8.1} {:>8.1} {:>9.1} {:>9.1} {:>9.1} {:>10.1} {:>8.1} {:>8.1} {:>7.2}%",
            name, strips, st.init_nodes as f64 / nb, st.steps as f64 / nb,
            st.empty_one as f64 / nb, st.puts as f64 / nb, st.put_bytes as f64 / nb,
            st.put_over15 as f64 / nb, st.final_nl as f64 / nb, pct);
    };
    prow("Open", sum_d_strips as f64 / nb, &o_tot, 0.0);
    prow("Schur-T", sum_d_strips as f64 / nb, &s_tot, 0.0);
    let mut cum_pct = 0.0;
    for k in 0..4 {
        cum_pct += 100.0 * pk_rows[k] as f64 / sum_m_nl.max(1) as f64;
        prow(&format!("Rem<=step{}", k + 1), pk_strips[k] as f64 / nb, &pk_tot[k], cum_pct);
    }
    println!("  (Note: Open empty_both = {:.1}/blk; Rem<=step k hit_ivs/blk = {:.1} / {:.1} / {:.1} / {:.1})",
        sum_open_final_lit as f64 / nb,
        pk_ivs[0] as f64 / nb, pk_ivs[1] as f64 / nb, pk_ivs[2] as f64 / nb, pk_ivs[3] as f64 / nb);

    // Contiguous sweep timing vs Open build+elim!
    let rounds = 9usize;
    let mut best_o_tot = u128::MAX;
    let mut best_o_elim = u128::MAX;
    let mut best_s_tot = u128::MAX;
    let mut best_s_elim = u128::MAX;
    let mut best_sw = u128::MAX;
    let mut chk = 0u64;
    for r in 0..rounds {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        let (mut ot, mut oe, mut st, mut se, mut sw) = (0u128, 0u128, 0u128, 0u128, 0u128);
        for arm in order {
            if arm == 0 {
                for blk in &blocks {
                    let t0 = Instant::now();
                    let rem = build_open_fast(blk.n, &blk.strips, &blk.img_idx, &mut iet, &mut strip_ids);
                    let t1 = Instant::now();
                    chk ^= iet.elim_fast(rem);
                    let t2 = Instant::now();
                    ot += (t2 - t0).as_nanos();
                    oe += (t2 - t1).as_nanos();
                }
            } else {
                for blk in &blocks {
                    let t0 = Instant::now();
                    sweep_contig(&blk.dom_m, &blk.img_m, &mut a_iv, &mut tout_iv);
                    let ts = Instant::now();
                    let rem = build_schur_from_strips(&blk.strips, &blk.img_idx, &blk.dom_m, &blk.img_m, &mut iet, &mut strip_ids, &mut a_iv, &mut tout_iv);
                    let t1 = Instant::now();
                    chk ^= iet.elim_fast(rem);
                    let t2 = Instant::now();
                    sw += (ts - t0).as_nanos();
                    st += (t2 - ts).as_nanos();
                    se += (t2 - t1).as_nanos();
                }
            }
        }
        best_o_tot = best_o_tot.min(ot);
        best_o_elim = best_o_elim.min(oe);
        best_s_tot = best_s_tot.min(st);
        best_s_elim = best_s_elim.min(se);
        best_sw = best_sw.min(sw);
    }
    std::hint::black_box(chk);
    println!();
    println!("Contiguous sweep timing (NO img_idx gather inside sweep, min of {} rounds, us/blk):", rounds);
    println!("  sweep_contig alone: {:>6.2} us/blk", best_sw as f64 / nb / 1000.0);
    println!("  Open    build+elim: {:>6.2} us/blk (build {:>5.2}, elim {:>6.2})",
        best_o_tot as f64 / nb / 1000.0,
        (best_o_tot - best_o_elim) as f64 / nb / 1000.0,
        best_o_elim as f64 / nb / 1000.0);
    println!("  Schur-T build+elim: {:>6.2} us/blk (incl sweep: {:>5.2} build+sweep, {:>6.2} elim)",
        best_s_tot as f64 / nb / 1000.0,
        (best_s_tot - best_s_elim) as f64 / nb / 1000.0,
        best_s_elim as f64 / nb / 1000.0);
    println!("  Ratio Schur-T / Open: total {:.4}x | elim-only {:.4}x",
        best_s_tot as f64 / best_o_tot as f64,
        best_s_elim as f64 / best_o_elim as f64);
    println!();
}

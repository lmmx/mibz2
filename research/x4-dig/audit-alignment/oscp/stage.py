#!/usr/bin/env python3
"""Stage disposable copies of mibz2 for `decoder-composition--open-strip-chain-precollapse`.

Arms:
  Q      : unchanged Qbase control from pinned commit (LIMIT=16)
  M1     : exact strip-to-strip chain precollapse (to_y == from_x && w_y == w_x) in FlatSliceElim
  P0     : #3449 paired-gap (hole_form/hole_reduce/hole_release with hoisted v load) on Qbase
  M1P    : M1 exact strip-chain precollapse composed with #3449 paired-gap
  M1_L12 : M1 exact strip-chain precollapse + pre-build link skipping via LIMIT=12

Optional `--instrument`: adds lightweight per-stage atomic nanosecond counters inside
`induced_out_scratch_flat_with` and `src/open.rs` for separate diagnostic attribution ONLY;
never used in timed comparison binaries.

No production files in the repository are modified; all patches apply strictly inside <dest>.
"""
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, label: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: expected 1 match for {label}, found {n}")
    return text.replace(old, new, 1)


FLAT_ALLOC_CHAIN = """    #[inline(always)]
    fn alloc_chain(&mut self, len: usize) -> Option<(usize, u32)> {
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > self.limit {
            self.failed = true;
            return None;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        Some((p, ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)))
    }

    #[inline(always)]
    fn bytes(&self, p: usize, n: usize) -> &[u8] {"""


M1_BODY = """        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (node_arena, scratch_tail) = if ns >= 2 && arena.len() >= nodes_words + 3 * ns {
            let (na, st) = arena.split_at_mut(nodes_words);
            (na, Some(&mut st[..3 * ns]))
        } else {
            (arena, None)
        };
        let mut e = FlatSliceElim::<L> {
            a: node_arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0u32;
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut remaining = n;

        if let Some(scratch) = scratch_tail {
            const HAS_PRED: u32 = 1 << 31;
            let (next_ex, rest_s) = scratch.split_at_mut(ns);
            let (dom_rep, img_rep) = rest_s.split_at_mut(ns);
            next_ex.fill(u32::MAX);
            dom_rep.fill(0);
            img_rep.fill(0);

            // O(ns) two-pointer exact strip-to-strip match: to_y == from_x && w_y == w_x.
            let mut di = 0usize;
            let mut exact_matches = 0usize;
            for &y_u32 in image_order.iter() {
                let y = y_u32 as usize;
                let ty = strips_raw[3 * y + 1];
                let wy = strips_raw[3 * y + 2] >> 8;
                while di < ns && strips_raw[3 * di] < ty {
                    di += 1;
                }
                if di < ns && strips_raw[3 * di] == ty && (strips_raw[3 * di + 2] >> 8) == wy {
                    next_ex[y] = di as u32;
                    dom_rep[di] = HAS_PRED;
                    exact_matches += 1;
                }
            }

            if exact_matches > 0 {
                for h in 0..ns {
                    if dom_rep[h] == HAS_PRED {
                        dom_rep[h] = 0;
                        continue;
                    }
                    let mut cur = h;
                    let mut nxt = next_ex[cur];
                    if nxt == u32::MAX {
                        let s = Strip::unpack(&strips_raw[3 * h..3 * h + 3]);
                        let id = e.node(s.width, flat_atom(s.byte));
                        widest = widest.max(s.width);
                        dom_rep[h] = id;
                        img_rep[h] = id;
                    } else {
                        let mut len = 1usize;
                        while nxt != u32::MAX {
                            cur = nxt as usize;
                            nxt = next_ex[cur];
                            len += 1;
                        }
                        let Some((p, word)) = e.tape.alloc_chain(len) else {
                            return None;
                        };
                        let mut c = h;
                        let mut step = 0usize;
                        loop {
                            e.tape.v[p + len - 1 - step] = (strips_raw[3 * c + 2] & 0xFF) as u8;
                            let nc = next_ex[c];
                            if nc == u32::MAX {
                                break;
                            }
                            c = nc as usize;
                            step += 1;
                        }
                        let w = strips_raw[3 * h + 2] >> 8;
                        let id = e.node(w, word);
                        widest = widest.max(w);
                        dom_rep[h] = id;
                        img_rep[cur] = id;
                    }
                }

                // Domain order with gap merging across dead strips; rle_meta.ret_start exact.
                let mut x = 0u32;
                let mut pending = 0u32;
                let mut rem_dom = 0u32;
                let mut cum_ret = 0u32;
                let mut fb = 0usize;
                for i in 0..ns {
                    let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                    if x < s.from {
                        if collect_meta {
                            while fb < 256 && rle_meta.first[fb] <= x {
                                rle_meta.ret_start[fb] = cum_ret;
                                fb += 1;
                            }
                            while fb < 256 && rle_meta.first[fb] < s.from {
                                rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                                fb += 1;
                            }
                            cum_ret += s.from - x;
                        }
                        pending += s.from - x;
                    }
                    let rep = dom_rep[i];
                    if rep != 0 {
                        if pending > 0 {
                            widest = widest.max(pending);
                            let id = e.node(pending, 0);
                            e.append_to(&mut order[0], id, 0);
                            e.append_to(&mut terminals[1], id, 1);
                            rem_dom += pending;
                            pending = 0;
                        }
                        e.append_to(&mut order[0], rep, 0);
                        rem_dom += s.width;
                    }
                    x = s.from + s.width;
                }
                if x < n {
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= x {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < n {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                            fb += 1;
                        }
                        cum_ret += n - x;
                    }
                    pending += n - x;
                }
                if pending > 0 {
                    widest = widest.max(pending);
                    let id = e.node(pending, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                    rem_dom += pending;
                }
                if collect_meta {
                    while fb <= 256 {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                }

                // Image order with gap merging across dead strips.
                x = 0;
                pending = 0;
                let mut rem_img = 0u32;
                for &i in image_order.iter() {
                    let idx = i as usize;
                    let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                    if x < s.to {
                        pending += s.to - x;
                    }
                    let rep = img_rep[idx];
                    if rep != 0 {
                        if pending > 0 {
                            widest = widest.max(pending);
                            let id = e.node(pending, 0);
                            e.append_to(&mut order[1], id, 1);
                            e.append_to(&mut terminals[0], id, 0);
                            rem_img += pending;
                            pending = 0;
                        }
                        e.append_to(&mut order[1], rep, 1);
                        rem_img += s.width;
                    }
                    x = s.to + s.width;
                }
                if x < n {
                    pending += n - x;
                }
                if pending > 0 {
                    widest = widest.max(pending);
                    let id = e.node(pending, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                    rem_img += pending;
                }
                debug_assert_eq!(rem_dom, rem_img);
                remaining = rem_dom;
            } else {
                for i in 0..ns {
                    let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                    e.node(s.width, flat_atom(s.byte));
                    widest = widest.max(s.width);
                }
                let mut x = 0u32;
                let mut cum_ret = 0u32;
                let mut fb = 0usize;
                for i in 0..ns {
                    let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                    if x < s.from {
                        if collect_meta {
                            while fb < 256 && rle_meta.first[fb] <= x {
                                rle_meta.ret_start[fb] = cum_ret;
                                fb += 1;
                            }
                            while fb < 256 && rle_meta.first[fb] < s.from {
                                rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                                fb += 1;
                            }
                            cum_ret += s.from - x;
                        }
                        widest = widest.max(s.from - x);
                        let id = e.node(s.from - x, 0);
                        e.append_to(&mut order[0], id, 0);
                        e.append_to(&mut terminals[1], id, 1);
                    }
                    e.append_to(&mut order[0], i as u32 + 1, 0);
                    x = s.from + s.width;
                }
                if x < n {
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= x {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < n {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                            fb += 1;
                        }
                        cum_ret += n - x;
                    }
                    widest = widest.max(n - x);
                    let id = e.node(n - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                if collect_meta {
                    while fb <= 256 {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                }
                x = 0;
                for &i in image_order.iter() {
                    let idx = i as usize;
                    let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                    if x < s.to {
                        widest = widest.max(s.to - x);
                        let id = e.node(s.to - x, 0);
                        e.append_to(&mut order[1], id, 1);
                        e.append_to(&mut terminals[0], id, 0);
                    }
                    e.append_to(&mut order[1], i + 1, 1);
                    x = s.to + s.width;
                }
                if x < n {
                    widest = widest.max(n - x);
                    let id = e.node(n - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
            }
        } else {
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                widest = widest.max(s.width);
            }
            let mut x = 0u32;
            let mut cum_ret = 0u32;
            let mut fb = 0usize;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= x {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < s.from {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                            fb += 1;
                        }
                        cum_ret += s.from - x;
                    }
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < n {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += n - x;
                }
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            if collect_meta {
                while fb <= 256 {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let mut steps = 0;"""


PAIRED_GAP_HELPER = """
// #3449 paired-gap helper (safe Rust; optional M1 exact strip-chain precollapse).
// Node layout: [J | next_A<<16, S | T<<16 (then bottom), width, word].
#[inline(always)]
fn pg_pair(a: &mut [u32], g: usize, b: usize) {
    a[g * 4 + 1] = (a[g * 4 + 1] & 0xFFFF_0000) | b as u32;
    a[b * 4 + 1] = (a[b * 4 + 1] & 0xFFFF) | ((g as u32) << 16);
}

#[inline(never)]
fn pg_reduce(
    a: &mut [u32],
    mut x: usize,
    mut y: usize,
    mut h: usize,
    mut left: u32,
    tape: &mut FlatSlice,
    steps: &mut usize,
) -> Option<(usize, usize, usize)> {
    let mut taken = 0usize;
    while left != 0 {
        let wx = a[x * 4 + 2];
        let wy = a[y * 4 + 2];
        taken += 1;
        if wx < wy {
            a[h * 4] = x as u32;
            if x != y {
                let w = tape.put(a[x * 4 + 3], a[y * 4 + 3]);
                if tape.failed {
                    return None;
                }
                a[x * 4 + 3] = w;
            }
            a[y * 4 + 2] = wy - wx;
            left -= wx;
            h = x;
            x = a[x * 4] as usize;
        } else {
            let v = (a[y * 4 + 1] >> 16) as usize;
            a[h * 4] = y as u32;
            if x != y {
                let w = tape.put(a[x * 4 + 3], a[y * 4 + 3]);
                if tape.failed {
                    return None;
                }
                a[y * 4 + 3] = w;
            }
            if wy < wx {
                a[x * 4 + 2] = wx - wy;
                left -= wy;
                h = v;
                y = a[v * 4] as usize;
            } else {
                left -= wx;
                let p = a[x * 4] as usize;
                let q = a[v * 4] as usize;
                let u = (a[x * 4 + 1] & 0xFFFF) as usize;
                pg_pair(a, v, u);
                if x != y {
                    let b = (a[x * 4 + 1] >> 16) as usize;
                    pg_pair(a, b, y);
                }
                h = if x == v { 0 } else { v };
                x = p;
                y = q;
            }
        }
    }
    *steps = taken;
    Some((x, y, h))
}

#[inline(never)]
fn pg_release(a: &mut [u32], x: usize, mut y: usize, h: usize, mut sum: u32) -> usize {
    let mut next = h;
    while y != 0 {
        let g = (a[y * 4 + 1] >> 16) as usize;
        let w = a[y * 4 + 2];
        assert!(w > 0 && w <= sum);
        sum -= w;
        a[y * 4 + 1] = sum;
        a[y * 4] |= (next as u32) << 16;
        if g == h {
            y = x;
            next = 0;
        } else {
            y = (a[g * 4] & 0xFFFF) as usize;
            next = g;
        }
    }
    assert_eq!(sum, 0);
    next
}

impl Kernel {
    fn induced_out_scratch_paired_gap<const PRECOLLAPSE: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let mut tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let gnodes_words = 4 * (most + 1);
        let scratch_need = if PRECOLLAPSE { 3 * ns } else { ns };
        if edges.len() < 4 * ns + gnodes_words + scratch_need {
            return None;
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (a, scratch) = arena.split_at_mut(gnodes_words);
        a[0..4].fill(0);

        let mut t = 0usize;
        let mut y = 0usize;
        let mut widest = 0u32;
        let mut rem_dom = 0u32;
        let mut rem_img = 0u32;
        let x: usize;

        if PRECOLLAPSE && ns >= 2 {
            const HAS_PRED: u32 = 1 << 31;
            let (next_ex, rest_s) = scratch[..3 * ns].split_at_mut(ns);
            let (dom_flag, img_id) = rest_s.split_at_mut(ns);
            next_ex.fill(u32::MAX);
            dom_flag.fill(0);
            img_id.fill(0);

            let mut di = 0usize;
            for &y_u32 in image_order.iter() {
                let yi = y_u32 as usize;
                let ty = strips_raw[3 * yi + 1];
                let wy = strips_raw[3 * yi + 2] >> 8;
                while di < ns && strips_raw[3 * di] < ty {
                    di += 1;
                }
                if di < ns && strips_raw[3 * di] == ty && (strips_raw[3 * di + 2] >> 8) == wy {
                    next_ex[yi] = di as u32;
                    dom_flag[di] = HAS_PRED;
                }
            }

            let mut start = 0u32;
            let mut pending = 0u32;
            let mut cum_ret = 0u32;
            let mut fb = 0usize;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if start < s.from {
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= start {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < s.from {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - start);
                            fb += 1;
                        }
                        cum_ret += s.from - start;
                    }
                    pending += s.from - start;
                }
                if dom_flag[i] != HAS_PRED {
                    if pending > 0 {
                        widest = widest.max(pending);
                        t += 1;
                        a[t * 4] = (t - 1) as u32;
                        a[t * 4 + 1] = 0;
                        a[t * 4 + 2] = pending;
                        a[t * 4 + 3] = 0;
                        pg_pair(a, y + 1, t);
                        y = t;
                        rem_dom += pending;
                        pending = 0;
                    }
                    let mut cur = i;
                    let mut nxt = next_ex[cur];
                    let word = if nxt == u32::MAX {
                        flat_atom(s.byte)
                    } else {
                        let mut len = 1usize;
                        while nxt != u32::MAX {
                            cur = nxt as usize;
                            nxt = next_ex[cur];
                            len += 1;
                        }
                        let (p, w) = tape.alloc_chain(len)?;
                        let mut c = i;
                        let mut step = 0usize;
                        loop {
                            tape.v[p + len - 1 - step] = (strips_raw[3 * c + 2] & 0xFF) as u8;
                            let nc = next_ex[c];
                            if nc == u32::MAX {
                                break;
                            }
                            c = nc as usize;
                            step += 1;
                        }
                        w
                    };
                    t += 1;
                    a[t * 4] = (t - 1) as u32;
                    a[t * 4 + 1] = 0;
                    a[t * 4 + 2] = s.width;
                    a[t * 4 + 3] = word;
                    img_id[cur] = t as u32;
                    widest = widest.max(s.width);
                    rem_dom += s.width;
                }
                start = s.from + s.width;
            }
            if start < n {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= start {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < n {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - start);
                        fb += 1;
                    }
                    cum_ret += n - start;
                }
                pending += n - start;
            }
            if pending > 0 {
                widest = widest.max(pending);
                t += 1;
                a[t * 4] = (t - 1) as u32;
                a[t * 4 + 1] = 0;
                a[t * 4 + 2] = pending;
                a[t * 4 + 3] = 0;
                pg_pair(a, y + 1, t);
                y = t;
                rem_dom += pending;
            }
            if collect_meta {
                while fb <= 256 {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
            }
            x = t;
            // Clear S/T slots for nodes above x (will be filled lazily via pg_pair)
            for k in (x + 1)..=(most) {
                a[k * 4 + 1] = 0;
            }
            start = 0;
            pending = 0;
            for &j in image_order.iter() {
                let idx = j as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if start < s.to {
                    pending += s.to - start;
                }
                let b = img_id[idx] as usize;
                if b != 0 {
                    if pending > 0 {
                        widest = widest.max(pending);
                        t += 1;
                        a[t * 4] = (t - 1) as u32;
                        a[t * 4 + 2] = pending;
                        a[t * 4 + 3] = 0;
                        pg_pair(a, y + 1, t);
                        y = t;
                        rem_img += pending;
                        pending = 0;
                    }
                    pg_pair(a, y + 1, b);
                    y = b;
                    rem_img += s.width;
                }
                start = s.to + s.width;
            }
            if start < n {
                pending += n - start;
            }
            if pending > 0 {
                widest = widest.max(pending);
                t += 1;
                a[t * 4] = (t - 1) as u32;
                a[t * 4 + 2] = pending;
                a[t * 4 + 3] = 0;
                pg_pair(a, y + 1, t);
                y = t;
                rem_img += pending;
            }
        } else {
            let ids = &mut scratch[..ns];
            let mut start = 0u32;
            let mut cum_ret = 0u32;
            let mut fb = 0usize;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if start < s.from {
                    if collect_meta {
                        while fb < 256 && rle_meta.first[fb] <= start {
                            rle_meta.ret_start[fb] = cum_ret;
                            fb += 1;
                        }
                        while fb < 256 && rle_meta.first[fb] < s.from {
                            rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - start);
                            fb += 1;
                        }
                        cum_ret += s.from - start;
                    }
                    let w = s.from - start;
                    widest = widest.max(w);
                    t += 1;
                    a[t * 4] = (t - 1) as u32;
                    a[t * 4 + 1] = 0;
                    a[t * 4 + 2] = w;
                    a[t * 4 + 3] = 0;
                    pg_pair(a, y + 1, t);
                    y = t;
                    rem_dom += w;
                }
                t += 1;
                a[t * 4] = (t - 1) as u32;
                a[t * 4 + 1] = 0;
                a[t * 4 + 2] = s.width;
                a[t * 4 + 3] = flat_atom(s.byte);
                ids[i] = t as u32;
                widest = widest.max(s.width);
                rem_dom += s.width;
                start = s.from + s.width;
            }
            if start < n {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= start {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < n {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - start);
                        fb += 1;
                    }
                    cum_ret += n - start;
                }
                let w = n - start;
                widest = widest.max(w);
                t += 1;
                a[t * 4] = (t - 1) as u32;
                a[t * 4 + 1] = 0;
                a[t * 4 + 2] = w;
                a[t * 4 + 3] = 0;
                pg_pair(a, y + 1, t);
                y = t;
                rem_dom += w;
            }
            if collect_meta {
                while fb <= 256 {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
            }
            x = t;
            for k in (x + 1)..=(most) {
                a[k * 4 + 1] = 0;
            }
            start = 0;
            for &j in image_order.iter() {
                let idx = j as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if start < s.to {
                    let w = s.to - start;
                    widest = widest.max(w);
                    t += 1;
                    a[t * 4] = (t - 1) as u32;
                    a[t * 4 + 2] = w;
                    a[t * 4 + 3] = 0;
                    pg_pair(a, y + 1, t);
                    y = t;
                    rem_img += w;
                }
                let b = ids[idx] as usize;
                pg_pair(a, y + 1, b);
                y = b;
                rem_img += s.width;
                start = s.to + s.width;
            }
            if start < n {
                let w = n - start;
                widest = widest.max(w);
                t += 1;
                a[t * 4] = (t - 1) as u32;
                a[t * 4 + 2] = w;
                a[t * 4 + 3] = 0;
                pg_pair(a, y + 1, t);
                y = t;
                rem_img += w;
            }
        }

        if widest > CERTIFIED_WIDTH || t + 1 > most {
            return None;
        }
        debug_assert_eq!(rem_dom, rem_img);
        pg_pair(a, y + 1, 0);
        let w_rot = (a[(x + 1) * 4 + 1] & 0xFFFF) as usize;
        if x < t {
            let first = (a[4 + 1] & 0xFFFF) as usize;
            let after = (a[(t + 1) * 4 + 1] & 0xFFFF) as usize;
            a[(x + 1) * 4] = 0;
            a[4] = t as u32;
            pg_pair(a, x + 1, first);
            pg_pair(a, 1, after);
        }
        let h = if y == x {
            0
        } else if y == t {
            1
        } else {
            y + 1
        };
        if h != 0 {
            pg_pair(a, h, w_rot);
        }
        stats.open_nodes = t;
        stats.spirals = false;
        let mut steps = 0usize;
        let (rx, ry, rh) = pg_reduce(a, x, y, h, rem_dom, &mut tape, &mut steps)?;
        stats.steps = steps;
        let head = pg_release(a, rx, ry, rh, stats.retained as u32);
        let live_words = 4 * (t + 2);

        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = head as u32;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                let base = id as usize * 4;
                let node_width = live[base + 2];
                let node_word = live[base + 3];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[base + 1] + in_node;
                let (p, wlen) = tape.get(node_word);
                if collect_meta {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a_byte as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a_byte as u8;
                    let code = lens.len() as u32;
                    if collect_meta {
                        let ab = a_byte as u8;
                        if arr[wlen - 1] == ab {
                            let mut max_j = 2u8;
                            if wlen >= 2 && arr[wlen - 2] == ab {
                                max_j = 3;
                                if wlen >= 3 && arr[wlen - 3] == ab {
                                    max_j = 4;
                                }
                            }
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: ab,
                                    max_j,
                                });
                        }
                        if wlen >= 4
                            && super::super::interval_rle::swar_u128_has_interior_quartet(
                                arr,
                                wlen + 1,
                            )
                        {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a_byte as u8);
                    let (code, long_flags) = if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old_raw = long_table[idx];
                        let old = if collect_meta {
                            (old_raw & 0xFFFF) as usize
                        } else {
                            old_raw as usize
                        };
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            let flags = if collect_meta {
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            if !collect_meta {
                                long_table[idx] = code;
                            } else if code < 65_536 {
                                long_table[idx] = (u32::from(flags) << 16) | code;
                            }
                            (code, flags)
                        }
                    } else {
                        let flags = if collect_meta {
                            let bytes = &spelling[start..];
                            super::super::interval_rle::scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        (code, flags)
                    };
                    if collect_meta {
                        let suff = long_flags & 7;
                        if suff >= 2 {
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: a_byte as u8,
                                    max_j: suff,
                                });
                        }
                        if (long_flags >> 3) != 0 {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    code
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = live[base] >> 16;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        if collect_meta {
            rle_meta.valid = true;
        }
        Some(cursors)
    }
}
"""


HOISTED_V = """            let v = (a[y * 4 + 1] >> 16) as usize;
            a[h * 4] = y as u32;
            if x != y {
                let w = tape.put(a[x * 4 + 3], a[y * 4 + 3]);
                if tape.failed {
                    return None;
                }
                a[y * 4 + 3] = w;
            }
"""
UNHOISTED_V = """            a[h * 4] = y as u32;
            if x != y {
                let w = tape.put(a[x * 4 + 3], a[y * 4 + 3]);
                if tape.failed {
                    return None;
                }
                a[y * 4 + 3] = w;
            }
            let v = (a[y * 4 + 1] >> 16) as usize;
"""


def patch_osf(text: str, arm: str) -> str:
    if arm == "Q":
        return text
    text = sub(
        text,
        """    #[inline(always)]
    fn bytes(&self, p: usize, n: usize) -> &[u8] {""",
        FLAT_ALLOC_CHAIN,
        "FlatSlice::alloc_chain",
    )
    if arm in ("M1", "M1_L12", "M1_L8"):
        old_start = """        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatSliceElim::<L> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);"""
        old_end = """        let (mut remaining, mut steps) = (n, 0);"""
        i0 = text.index(old_start, text.index("fn induced_out_scratch_flat_with"))
        i1 = text.index(old_end, i0) + len(old_end)
        text = text[:i0] + M1_BODY + text[i1:]
    elif arm in ("P0", "M1P", "H"):
        pre = "true" if arm == "M1P" else "false"
        old_disp = """        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };"""
        new_disp = f"""        let res = if self.wide(ns) {{
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        }} else {{
            match self.induced_out_scratch_paired_gap::<{pre}>(ns, n, thin, stats, most, scratch_out) {{
                Some(c) => Some(c),
                None => {{
                    self.rle_meta.reset();
                    self.bands.clear();
                    self.spelling.clear();
                    self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
                }}
            }}
        }};"""
        text = sub(text, old_disp, new_disp, f"dispatch {arm}")
        helper = PAIRED_GAP_HELPER
        if arm == "H":
            helper = helper.replace(HOISTED_V, UNHOISTED_V)
            assert helper != PAIRED_GAP_HELPER
        text = text + "\n" + helper
    else:
        sys.exit(f"unknown arm: {arm}")
    return text


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit("usage: stage.py <git_pin> <arm: Q|M1|P0|M1P|M1_L12|M1_L8> <dest_dir>")
    pin, arm, dest = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
    if dest.exists():
        sys.exit(f"stage: {dest} already exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    archive = subprocess.run(
        ["git", "-C", root, "archive", pin], check=True, capture_output=True
    ).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)
    osf = dest / "src/open/endpoint/out_scratch_flat.rs"
    osf.write_text(patch_osf(osf.read_text(), arm))
    # Expose the exact Qbase direct contiguous decode_parallel attempt on VM (as in #3622 qbase-wall-budget)
    # because `pool_workers_here` gates on physical i9-10900K topology.
    cont = dest / "src/placed/contiguous.rs"
    cont.write_text(sub(cont.read_text(), "pub(crate) mod budget;", "pub mod budget;", "budget visibility"))
    bud = dest / "src/placed/contiguous/budget.rs"
    bud.write_text(
        bud.read_text()
        + "\n/// Research entry (staged copies only): direct Qbase contiguous decode_parallel attempt.\n"
        + "pub fn oscp_attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {\n"
        + "    attempt_budget(data, workers, MAX_OUTPUT)\n"
        + "}\n"
    )
    if arm in ("M1_L12", "M1_L8"):
        new_lim = 12 if arm == "M1_L12" else 8
        op = dest / "src/open.rs"
        op.write_text(
            sub(
                op.read_text(),
                "pub(crate) const LIMIT: u32 = 16;",
                f"pub(crate) const LIMIT: u32 = {new_lim};",
                f"LIMIT={new_lim}",
            )
        )
    (dest / "examples/oscp.rs").write_text((HERE / "driver.rs").read_text())
    print(f"staged {pin} arm={arm} into {dest}")


if __name__ == "__main__":
    main()

//! Stage A: Protected `Open(L)` thick-strip contraction retaining `A = [l3, r3) U {orig_ptr}`.
//!
//! Includes:
//! - Guarded 240/256 compact OutQ (`512 B/chunk`, 16-rank guard zone) so `out_q_buf` stays small
//!   (`~320-450 KiB` vs `900 KiB`) while keeping 32-byte chunked writes for arbitrary `w`.
//! - Standard `Narrow`/`Wide` endpoint induction (`v5a`–`v5d`) and unpacked SoA `Narrow` endpoint
//!   induction (`v5e`, eliminating packed-link shift/mask ops).

#![forbid(unsafe_code)]
#![allow(clippy::chunks_exact_to_as_chunks, clippy::needless_range_loop)]

use crate::open_core::{
    long_slot, long_word, maximal, starts, Band, First, Links, Narrow, OpenCore, Wide,
    CERTIFIED_WIDTH, ID_BITS, INLINE, LONG, NARROW_NODES, RULE,
};
use std::time::Instant;

const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const SPIRAL_RULES: usize = 2 * 20 + 1;

/// Metadata describing where `A = [l3, r3) U {orig_ptr}` sits inside the contracted `0..m_1` domain.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProtectedMeta {
    pub m1: u32,
    pub a_lo: u32,
    pub a_len: u32,
    pub mark_1: u32,
    pub ns: usize,
    pub bits: u32,
    pub wide: bool,
    pub pass1_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
    pub peak_stage_a_bytes: usize,
}

const FCHUNK: usize = 240;
const FSTRIDE: usize = 256;
const FBYTES: usize = 2 * FSTRIDE; // 512 B/chunk, 16-rank guard zone
const NONE_C: u32 = u32::MAX;
const FEPOCH: u32 = 1 << 16;
const OVF_BIT: u32 = 1 << 31;

/// Guarded 240/256 OutQ spill state (fully charged in scratch accounting).
#[derive(Default)]
pub struct FastSpill {
    pub next: Vec<u32>,
    pub ovf: Vec<[u8; FBYTES]>,
    pub cuts: Vec<[u32; 256]>,
}

impl FastSpill {
    pub fn len_bytes(&self) -> usize {
        self.next.len() * 4 + self.ovf.len() * FBYTES + self.cuts.len() * 1024
    }

    pub fn clear_dead(&mut self) {
        self.next.clear();
        self.ovf.clear();
        self.cuts.clear();
    }
}

/// Unpacked SoA endpoint workspace for `v5e` (`#![forbid(unsafe_code)]`, fully charged in scratch).
#[derive(Default)]
pub struct SoaEndpointScratch {
    pub prev0: Vec<u16>,
    pub next0: Vec<u16>,
    pub prev1: Vec<u16>,
    pub next1: Vec<u16>,
    pub width: Vec<u32>,
    pub word: Vec<u32>,
    pub bottom: Vec<u32>,
    pub rules: Vec<[u32; 4]>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
}

impl SoaEndpointScratch {
    pub fn len_bytes(&self) -> usize {
        self.prev0.len() * 2
            + self.next0.len() * 2
            + self.prev1.len() * 2
            + self.next1.len() * 2
            + self.width.len() * 4
            + self.word.len() * 4
            + self.bottom.len() * 4
            + self.rules.len() * 16
            + self.pairs.len() * 4
            + self.contents.len() * 4
    }

    pub fn clear_dead(&mut self) {
        self.prev0.clear();
        self.next0.clear();
        self.prev1.clear();
        self.next1.clear();
        self.width.clear();
        self.word.clear();
        self.bottom.clear();
        self.rules.clear();
    }
}

struct FastQueuesExact<'a> {
    out: &'a mut [u8],
    spill: &'a mut FastSpill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    fill: [u32; 256],
}

impl<'a> FastQueuesExact<'a> {
    fn new(out: &'a mut [u8], spill: &'a mut FastSpill) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Self {
            in_out: (out.len() / FBYTES) as u32,
            out,
            spill,
            chunks: 0,
            heads: [NONE_C; 256],
            tails: [NONE_C; 256],
            fill: [OVF_BIT | (FCHUNK as u32); 256],
        }
    }

    #[inline(always)]
    fn push(&mut self, a: usize, m: u32, w: u32, thin: &[u32; 256]) {
        let f = self.fill[a];
        let next_f = f.wrapping_add(w);
        let lo = m & (FEPOCH - 1);
        if w <= 16 && next_f <= FCHUNK as u32 && lo + w < FEPOCH {
            let at = self.tails[a] as usize * FBYTES + 2 * (f as usize);
            let lo16 = lo as u16;
            let iota: [u16; 16] = std::array::from_fn(|i| lo16.wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] = next_f;
            return;
        }
        self.push_slow_wide(a, m, w, thin);
    }

    #[cold]
    #[inline(never)]
    fn push_slow_wide(&mut self, a: usize, mut m: u32, w: u32, thin: &[u32; 256]) {
        let mut pushed = 0u32;
        while pushed < w {
            let f_cur = (self.fill[a] & !OVF_BIT) as usize;
            if f_cur == FCHUNK {
                self.take_chunk(a);
            }
            let f = (self.fill[a] & !OVF_BIT) as usize;
            let lo = m & (FEPOCH - 1);
            let take = (w - pushed).min((FCHUNK - f) as u32).min(FEPOCH - lo);
            let tail = self.tails[a];
            let dst_chunk: &mut [u8] = if tail < self.in_out {
                let base = tail as usize * FBYTES;
                &mut self.out[base..base + FBYTES]
            } else {
                &mut self.spill.ovf[(tail - self.in_out) as usize][..]
            };
            let mut off = 2 * f;
            let mut cur_lo = lo as u16;
            let mut rem = take as usize;
            while rem >= 16 {
                let iota: [u16; 16] = std::array::from_fn(|i| cur_lo.wrapping_add(i as u16));
                for (d, v) in dst_chunk[off..off + 32].chunks_exact_mut(2).zip(iota) {
                    d.copy_from_slice(&v.to_le_bytes());
                }
                off += 32;
                cur_lo = cur_lo.wrapping_add(16);
                rem -= 16;
            }
            if rem > 0 {
                let iota: [u16; 16] = std::array::from_fn(|i| cur_lo.wrapping_add(i as u16));
                for (d, v) in dst_chunk[off..off + 32].chunks_exact_mut(2).zip(iota) {
                    d.copy_from_slice(&v.to_le_bytes());
                }
            }
            let ovf_flag = self.fill[a] & OVF_BIT;
            self.fill[a] = ovf_flag | ((f as u32) + take);
            m += take;
            pushed += take;
            if lo + take == FEPOCH {
                let mut cut = *thin;
                cut[a] += pushed;
                self.spill.cuts.push(cut);
            }
        }
    }

    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            self.spill.ovf.push([0u8; FBYTES]);
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE_C);
        }
        self.spill.next[id as usize] = NONE_C;
        let tail = self.tails[a];
        if tail == NONE_C {
            self.heads[a] = id;
        } else {
            self.spill.next[tail as usize] = id;
        }
        self.tails[a] = id;
        self.fill[a] = if id < self.in_out { 0 } else { OVF_BIT };
    }
}

struct FastReader<'a> {
    out: &'a [u8],
    spill: &'a FastSpill,
    in_out: u32,
    a: usize,
    id: u32,
    at: usize,
    read: u32,
    epoch: u32,
    cut: u32,
}

impl<'a> FastReader<'a> {
    fn new(out: &'a [u8], spill: &'a FastSpill, heads: &[u32; 256], in_out: u32, a: usize) -> Self {
        let cut = spill.cuts.first().map_or(u32::MAX, |c| c[a]);
        Self {
            out,
            spill,
            in_out,
            a,
            id: heads[a],
            at: 0,
            read: 0,
            epoch: 0,
            cut,
        }
    }

    #[inline(always)]
    fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let span = dst.len();
        if self.at + span <= FCHUNK && self.read + span as u32 <= self.cut && self.id < self.in_out
        {
            let hi = pack | (self.epoch << 16);
            let at = self.id as usize * FBYTES + 2 * self.at;
            for (e, s) in dst
                .iter_mut()
                .zip(self.out[at..at + 2 * span].chunks_exact(2))
            {
                *e = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
            }
            self.at += span;
            self.read += span as u32;
        } else {
            self.wire_slow(dst, pack);
        }
    }

    #[cold]
    #[inline(never)]
    fn wire_slow(&mut self, mut dst: &mut [u32], pack: u32) {
        while !dst.is_empty() {
            while self.read == self.cut {
                self.epoch += 1;
                self.cut = self
                    .spill
                    .cuts
                    .get(self.epoch as usize)
                    .map_or(u32::MAX, |c| c[self.a]);
            }
            if self.at == FCHUNK {
                self.id = self.spill.next[self.id as usize];
                self.at = 0;
            }
            let take = dst
                .len()
                .min(FCHUNK - self.at)
                .min((self.cut - self.read) as usize);
            let chunk: &[u8] = if self.id < self.in_out {
                let at = self.id as usize * FBYTES;
                &self.out[at..at + FBYTES]
            } else {
                &self.spill.ovf[(self.id - self.in_out) as usize][..]
            };
            let hi = pack | (self.epoch << 16);
            let (now, rest) = dst.split_at_mut(take);
            for (e, s) in now
                .iter_mut()
                .zip(chunk[2 * self.at..2 * (self.at + take)].chunks_exact(2))
            {
                *e = hi | u32::from(u16::from_le_bytes([s[0], s[1]]));
            }
            self.at += take;
            self.read += take as u32;
            dst = rest;
        }
    }
}

struct ProtectedFastPass<'a> {
    queues: FastQueuesExact<'a>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    f: First,
    l3: u32,
    r3: u32,
    p: u32,
    limit: u32,
    a_lo: u32,
    a_lo_set: bool,
}

impl<'a> ProtectedFastPass<'a> {
    #[inline(always)]
    fn emit_piece(&mut self, c: u8, x: u32, w: u32, keep: bool) {
        if w == 0 {
            return;
        }
        let a = usize::from(c);
        let f = &mut self.f;
        if keep {
            if self.l3 < self.r3 && !self.a_lo_set && self.l3.wrapping_sub(x) < w {
                self.a_lo = f.m + (self.l3 - x);
                self.a_lo_set = true;
            }
            if self.p.wrapping_sub(x) < w {
                f.mark = f.m + (self.p - x);
            }
            self.queues.push(a, f.m, w, &f.thin);
            f.thin[a] += w;
            f.m += w;
        } else {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                let need = (at + 3).max(2 * self.edges.len()).max(1024);
                self.edges.reserve_exact(need - self.edges.len());
                self.edges.resize(need, 0);
            }
            self.edges[at..at + 3].copy_from_slice(&[
                x,
                f.thin[a] + f.thick_rows[a],
                (w << 8) | u32::from(c),
            ]);
            self.ns += 1;
            f.thick[a] += 1;
            f.thick_rows[a] += w;
        }
    }

    #[inline(always)]
    fn emit_outside(&mut self, c: u8, x: u32, w: u32) {
        if w == 0 {
            return;
        }
        if w <= self.limit {
            self.emit_piece(c, x, w, true);
        } else if self.p.wrapping_sub(x) >= w {
            self.emit_piece(c, x, w, false);
        } else {
            let lw = self.p - x;
            let rw = (x + w) - (self.p + 1);
            if lw > 0 {
                self.emit_piece(c, x, lw, lw <= self.limit);
            }
            self.emit_piece(c, self.p, 1, true);
            if rw > 0 {
                self.emit_piece(c, self.p + 1, rw, rw <= self.limit);
            }
        }
    }

    #[inline(always)]
    fn take(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= self.limit {
            self.emit_piece(c, pos, width, true);
            return;
        }
        let end = pos + width;
        let hits_a = self.l3 < self.r3 && pos < self.r3 && end > self.l3;
        let hits_p = self.p.wrapping_sub(pos) < width;
        if !hits_a && !hits_p {
            self.emit_piece(c, pos, width, false);
        } else {
            self.take_boundary(c, pos, end);
        }
    }

    #[cold]
    #[inline(never)]
    fn take_boundary(&mut self, c: u8, pos: u32, end: u32) {
        if self.l3 >= self.r3 {
            self.emit_outside(c, pos, end - pos);
            return;
        }
        if pos < self.l3 {
            let left_end = end.min(self.l3);
            self.emit_outside(c, pos, left_end - pos);
        }
        let mid_start = pos.max(self.l3);
        let mid_end = end.min(self.r3);
        if mid_start < mid_end {
            self.emit_piece(c, mid_start, mid_end - mid_start, true);
        }
        if end > self.r3 {
            let right_start = pos.max(self.r3);
            self.emit_outside(c, right_start, end - right_start);
        }
    }
}

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[inline(always)]
fn soa_len(rules: &[[u32; 4]], w: u32) -> u32 {
    if w <= 256 {
        u32::from(w != 0)
    } else {
        let r = &rules[(w - 257) as usize];
        let tag = r[3];
        if tag >> 28 == 0 {
            tag >> 24
        } else {
            r[2]
        }
    }
}

#[inline(always)]
fn soa_short_payload(rules: &[[u32; 4]], id: u32) -> u128 {
    if id <= 256 {
        return u128::from(id - 1);
    }
    let r = &rules[(id - 257) as usize];
    u128::from(r[0])
        | (u128::from(r[1]) << 32)
        | (u128::from(r[2]) << 64)
        | (u128::from(r[3] & 0x00ff_ffff) << 96)
}

#[inline(always)]
fn soa_join(rules: &mut Vec<[u32; 4]>, left: u32, right: u32) -> u32 {
    if left == 0 {
        return right;
    }
    if right == 0 {
        return left;
    }
    let id = rules.len() as u32 + 257;
    let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
    let (l_id, r_id) = (left & ID_MASK, right & ID_MASK);
    let len = if left_len < SATURATED && right_len < SATURATED {
        left_len + right_len
    } else {
        soa_len(rules, l_id) + soa_len(rules, r_id)
    };
    let rule = if len < INLINE as u32 {
        let bytes = soa_short_payload(rules, l_id)
            | (soa_short_payload(rules, r_id) << (8 * left_len))
            | (u128::from(len) << 120);
        [
            bytes as u32,
            (bytes >> 32) as u32,
            (bytes >> 64) as u32,
            (bytes >> 96) as u32,
        ]
    } else {
        [l_id, r_id, len, u32::MAX]
    };
    rules.push(rule);
    (len.min(SATURATED) << ID_BITS) | id
}

fn soa_power(rules: &mut Vec<[u32; 4]>, word: u32, q: u32) -> u32 {
    let (mut acc, mut base, mut e) = (0, word, q);
    loop {
        if e & 1 == 1 {
            acc = soa_join(rules, acc, base);
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = soa_join(rules, base, base);
    }
}

fn soa_append(rules: &mut [[u32; 4]], word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
    stack.clear();
    stack.push(word);
    while let Some(id) = stack.pop() {
        if id <= 256 {
            dest.push((id - 1) as u8);
        } else {
            let r = &mut rules[(id - 257) as usize];
            let tag = r[3];
            if tag >> 28 == 0 {
                let bytes = (u128::from(r[0])
                    | (u128::from(r[1]) << 32)
                    | (u128::from(r[2]) << 64)
                    | (u128::from(tag & 0x00ff_ffff) << 96))
                    .to_le_bytes();
                dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                continue;
            }
            if tag == u32::MAX {
                r[3] = 0x8000_0000 | dest.len() as u32;
                stack.push(r[1]);
                stack.push(r[0]);
            } else {
                let start = (tag & 0x7fff_ffff) as usize;
                let rlen = r[2] as usize;
                dest.extend_from_within(start..start + rlen);
            }
        }
    }
}

#[inline(always)]
fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
    let (low, high, middle) = if len == LONG {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
    } else {
        let value = u128::from_le_bytes(*entry);
        (value as u64, (value >> 64) as u64, 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

/// Unpacked SoA `Narrow` endpoint elimination (falls back to `Wide` if `most > 65536`).
fn finish_a6b_soa(
    core: &mut OpenCore,
    soa: &mut SoaEndpointScratch,
    ns: usize,
    n: u32,
    f: &First,
) -> ([usize; 256], usize) {
    let most = OpenCore::nodes_most(ns);
    if most > NARROW_NODES {
        let cursors = finish_a6b_open(core, ns, n, f);
        return (cursors, core.edges.len() * 4);
    }

    let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
    let first = starts(all);
    let mut write = starts(f.thick);

    let need_hdr = 4 * ns;
    if core.edges.len() < need_hdr {
        core.edges.resize(need_hdr, 0);
    }
    let (strips_raw, rest_edges) = core.edges.split_at_mut(3 * ns);
    let image_order = &mut rest_edges[..ns];
    for i in 0..ns {
        let sw = &mut strips_raw[3 * i..3 * i + 3];
        let byte = (sw[2] & 0xFF) as u8;
        let a = usize::from(byte);
        sw[1] += first[a];
        image_order[write[a] as usize] = i as u32;
        write[a] += 1;
    }

    soa.prev0.clear();
    soa.next0.clear();
    soa.prev1.clear();
    soa.next1.clear();
    soa.width.clear();
    soa.word.clear();
    soa.bottom.clear();
    soa.rules.clear();

    soa.prev0.resize(most, 0);
    soa.next0.resize(most, 0);
    soa.prev1.resize(most, 0);
    soa.next1.resize(most, 0);
    soa.width.resize(most, 0);
    soa.word.resize(most, 0);
    soa.bottom.resize(most, 0);
    if soa.rules.capacity() < ns * 4 {
        soa.rules.reserve(ns * 4 - soa.rules.capacity());
    }

    let mut nodes: u32 = 1; // 0 is sentinel
    let mut widest = 0u32;
    for i in 0..ns {
        let sw = &strips_raw[3 * i..3 * i + 3];
        let w = sw[2] >> 8;
        let b = (sw[2] & 0xFF) as u8;
        let id = nodes as usize;
        nodes += 1;
        soa.width[id] = w;
        soa.word[id] = literal(b);
        widest = widest.max(w);
    }

    let mut term0 = (0u16, 0u16);
    let mut term1 = (0u16, 0u16);
    let mut ord0 = (0u16, 0u16);
    let mut ord1 = (0u16, 0u16);

    #[inline(always)]
    fn append_side(prev: &mut [u16], next: &mut [u16], list: &mut (u16, u16), id: u16) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            next[*tail as usize] = id;
        }
        prev[id as usize] = *tail;
        *tail = id;
    }

    let mut x = 0u32;
    for i in 0..ns {
        let sw = &strips_raw[3 * i..3 * i + 3];
        let from = sw[0];
        let w = sw[2] >> 8;
        if x < from {
            let gw = from - x;
            widest = widest.max(gw);
            let id = nodes as u16;
            nodes += 1;
            soa.width[id as usize] = gw;
            soa.word[id as usize] = 0;
            append_side(&mut soa.prev0, &mut soa.next0, &mut ord0, id);
            append_side(&mut soa.prev1, &mut soa.next1, &mut term1, id);
        }
        append_side(&mut soa.prev0, &mut soa.next0, &mut ord0, (i + 1) as u16);
        x = from + w;
    }
    if x < n {
        let gw = n - x;
        widest = widest.max(gw);
        let id = nodes as u16;
        nodes += 1;
        soa.width[id as usize] = gw;
        soa.word[id as usize] = 0;
        append_side(&mut soa.prev0, &mut soa.next0, &mut ord0, id);
        append_side(&mut soa.prev1, &mut soa.next1, &mut term1, id);
    }

    x = 0;
    for &idx_u32 in image_order.iter() {
        let idx = idx_u32 as usize;
        let sw = &strips_raw[3 * idx..3 * idx + 3];
        let to = sw[1];
        let w = sw[2] >> 8;
        if x < to {
            let gw = to - x;
            widest = widest.max(gw);
            let id = nodes as u16;
            nodes += 1;
            soa.width[id as usize] = gw;
            soa.word[id as usize] = 0;
            append_side(&mut soa.prev1, &mut soa.next1, &mut ord1, id);
            append_side(&mut soa.prev0, &mut soa.next0, &mut term0, id);
        }
        append_side(&mut soa.prev1, &mut soa.next1, &mut ord1, (idx + 1) as u16);
        x = to + w;
    }
    if x < n {
        let gw = n - x;
        widest = widest.max(gw);
        let id = nodes as u16;
        soa.width[id as usize] = gw;
        soa.word[id as usize] = 0;
        append_side(&mut soa.prev1, &mut soa.next1, &mut ord1, id);
        append_side(&mut soa.prev0, &mut soa.next0, &mut term0, id);
    }

    let close_side = |prev: &mut [u16], next: &mut [u16], a: (u16, u16), b: (u16, u16)| {
        let mut p = 0u16;
        for (h, t) in [a, b] {
            if t == 0 {
                continue;
            }
            next[p as usize] = h;
            prev[h as usize] = p;
            p = t;
        }
        next[p as usize] = 0;
        prev[0] = p;
    };
    close_side(&mut soa.prev0, &mut soa.next0, term0, ord0);
    close_side(&mut soa.prev1, &mut soa.next1, term1, ord1);

    let spirals = widest > CERTIFIED_WIDTH;
    let mut left = n;
    let prev0 = &mut soa.prev0;
    let next0 = &mut soa.next0;
    let prev1 = &mut soa.prev1;
    let next1 = &mut soa.next1;
    let width = &mut soa.width;
    let word = &mut soa.word;
    let rules = &mut soa.rules;

    if !spirals {
        while left > 0 {
            let x = prev0[0] as usize;
            let y = prev1[0] as usize;
            let aw = width[x];
            let bw = width[y];
            let w = aw.min(bw);
            left -= w;
            if x == y {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let px1 = prev1[x];
                next1[px1 as usize] = 0;
                prev1[0] = px1;
                continue;
            }
            let nw = soa_join(rules, word[x], word[y]);
            if aw <= bw {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let ny0 = next0[y];
                prev0[x] = y as u16;
                next0[x] = ny0;
                next0[y] = x as u16;
                prev0[ny0 as usize] = x as u16;
                word[x] = nw;
                if aw == bw {
                    let py0 = prev0[y];
                    let ny0_c = next0[y];
                    next0[py0 as usize] = ny0_c;
                    prev0[ny0_c as usize] = py0;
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
                prev1[y] = x as u16;
                next1[y] = nx1;
                next1[x] = y as u16;
                prev1[nx1 as usize] = y as u16;
                word[y] = nw;
                width[x] = aw - w;
            }
        }
    } else {
        while left > 0 {
            let x = prev0[0] as usize;
            let y = prev1[0] as usize;
            let aw = width[x];
            let bw = width[y];
            if x != y {
                if aw > bw && prev1[y] as usize == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = soa_power(rules, word[x], q);
                    word[y] = soa_join(rules, head, word[y]);
                    width[x] = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && prev0[x] as usize == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = soa_power(rules, word[y], q);
                    word[x] = soa_join(rules, word[x], tail);
                    width[y] = bw - q * aw;
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            left -= w;
            if x == y {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let px1 = prev1[x];
                next1[px1 as usize] = 0;
                prev1[0] = px1;
                continue;
            }
            let nw = soa_join(rules, word[x], word[y]);
            if aw <= bw {
                let px0 = prev0[x];
                next0[px0 as usize] = 0;
                prev0[0] = px0;
                let ny0 = next0[y];
                prev0[x] = y as u16;
                next0[x] = ny0;
                next0[y] = x as u16;
                prev0[ny0 as usize] = x as u16;
                word[x] = nw;
                if aw == bw {
                    let py0 = prev0[y];
                    let ny0_c = next0[y];
                    next0[py0 as usize] = ny0_c;
                    prev0[ny0_c as usize] = py0;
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
                prev1[y] = x as u16;
                next1[y] = nx1;
                next1[x] = y as u16;
                prev1[nx1 as usize] = y as u16;
                word[y] = nw;
                width[x] = aw - w;
            }
        }
    }

    // Assign bottom offsets
    let mut first_n = soa.next1[0] as usize;
    let mut last_n = soa.prev1[0] as usize;
    let (mut lo, mut hi) = (0u32, f.m);
    while first_n != last_n {
        let nxt = soa.next1[first_n] as usize;
        let prv = soa.prev1[last_n] as usize;
        let fw = soa.width[first_n];
        hi -= soa.width[last_n];
        soa.bottom[first_n] = lo;
        soa.bottom[last_n] = hi;
        lo += fw;
        if nxt == last_n {
            debug_assert_eq!(lo, hi);
            break;
        }
        first_n = nxt;
        last_n = prv;
    }
    if first_n == last_n && first_n != 0 {
        soa.bottom[first_n] = lo;
    }

    core.bands.clear();
    core.spelling.clear();
    if n >= 65_536 {
        core.spelling.reserve_exact(48 * 1024);
    }
    core.inline16.clear();
    core.lens.clear();
    let cap_in = if n >= 65_536 { 1536 } else { 256 };
    if core.inline16.capacity() < cap_in {
        core.inline16.reserve(cap_in - core.inline16.capacity());
        core.lens.reserve(cap_in - core.lens.capacity());
    }
    for b in 0u8..=255 {
        let mut e = [0u8; INLINE];
        e[0] = b;
        core.inline16.push(e);
        core.lens.push(1);
    }

    const PAIR_WORDS: usize = 2048;
    const CONTENT_WORDS: usize = 4096;
    soa.pairs.clear();
    soa.pairs.resize(PAIR_WORDS, 0);
    soa.contents.clear();
    soa.contents.resize(CONTENT_WORDS, 0);

    let peak_soa = soa.len_bytes() + need_hdr * 4;

    let mut cursors = [0usize; 256];
    let mut id = soa.next0[0] as usize;
    let mut in_node = 0u32;
    let mut k = 0u32;
    let _ = SPIRAL_RULES;

    for a in 0..256 {
        cursors[a] = core.bands.len();
        let end = k + f.thin[a];
        while k < end {
            let nw = soa.width[id];
            let handle = soa.word[id];
            let take = (end - k).min(nw - in_node);
            let dst = soa.bottom[id] + in_node;
            let code = if handle == 0 {
                a as u32
            } else {
                let hid = handle & ID_MASK;
                let key = (hid << 8) | (a as u32);
                let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if soa.pairs[slot] == key {
                    soa.pairs[slot + 1]
                } else {
                    let start = core.spelling.len();
                    let height = (handle >> ID_BITS) as usize;
                    let memoized =
                        height >= INLINE && soa.rules[(hid - 257) as usize][3] != u32::MAX;
                    let (entry, len) = if height < INLINE {
                        let mut bytes = soa_short_payload(&soa.rules, hid).to_le_bytes();
                        bytes[height] = a as u8;
                        (bytes, (height + 1) as u8)
                    } else {
                        let s0 = core.spelling.len() as u32;
                        soa_append(&mut soa.rules, hid, &mut core.stack, &mut core.spelling);
                        core.spelling.push(a as u8);
                        (long_slot(s0, core.spelling.len() as u32), LONG)
                    };
                    let bytes = if len == LONG {
                        &core.spelling[start..]
                    } else {
                        &entry[..len as usize]
                    };
                    let index = spelling_hash(&entry, len, bytes) as usize & (CONTENT_WORDS - 1);
                    let old = soa.contents[index] as usize;
                    let same = old != 0
                        && core.lens[old] == len
                        && if len == LONG {
                            long_word(&core.inline16[old], &core.spelling) == bytes
                        } else {
                            core.inline16[old] == entry
                        };
                    let code = if same {
                        if len == LONG {
                            if memoized {
                                core.spelling.truncate(start);
                            } else {
                                core.spelling.pop();
                            }
                        }
                        old as u32
                    } else {
                        let c = core.lens.len() as u32;
                        core.inline16.push(entry);
                        core.lens.push(len);
                        soa.contents[index] = c;
                        c
                    };
                    soa.pairs[slot] = key;
                    soa.pairs[slot + 1] = code;
                    code
                }
            };
            core.bands.push(Band::new(k + take, dst, code));
            in_node += take;
            k += take;
            if in_node == nw {
                id = soa.next0[id] as usize;
                in_node = 0;
            }
        }
    }
    debug_assert_eq!(id, 0);
    soa.clear_dead();
    (cursors, peak_soa)
}

fn finish_a6b_open(core: &mut OpenCore, ns: usize, n: u32, f: &First) -> [usize; 256] {
    let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
    let first = starts(all);
    let mut write = starts(f.thick);
    let most = OpenCore::nodes_most(ns);
    let wide_links = most > NARROW_NODES;
    let stride = if wide_links {
        Wide::STRIDE
    } else {
        Narrow::STRIDE
    };
    let need = (4 * ns + (stride + RULE) * most).max(f.m as usize);
    if core.edges.len() < need {
        let add = need - core.edges.len();
        core.edges.reserve_exact(add);
        core.edges.resize(need, 0);
    }
    let (strips_raw, rest_edges) = core.edges.split_at_mut(3 * ns);
    let image_order = &mut rest_edges[..ns];
    for i in 0..ns {
        let sw = &mut strips_raw[3 * i..3 * i + 3];
        let byte = (sw[2] & 0xFF) as u8;
        let a = usize::from(byte);
        sw[1] += first[a];
        image_order[write[a] as usize] = i as u32;
        write[a] += 1;
    }
    core.bands.clear();
    core.spelling.clear();
    if n >= 65_536 {
        core.spelling.reserve_exact(48 * 1024);
    }
    if wide_links {
        core.induced_with::<Wide>(ns, n, f.m, &f.thin)
    } else {
        core.induced_with::<Narrow>(ns, n, f.m, &f.thin)
    }
}

#[allow(clippy::too_many_arguments)]
fn wire_fast_outq(
    core: &mut OpenCore,
    fast_spill: &FastSpill,
    out_q_slice: &[u8],
    heads: &[u32; 256],
    in_out: u32,
    cursors: &[usize; 256],
    m: usize,
) -> (u32, bool) {
    let bits = (u32::BITS - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    core.edges.resize(m, 0);
    core.extra.clear();
    if wide {
        core.extra.resize(m, 0);
    }
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
        let mut reader = FastReader::new(out_q_slice, fast_spill, heads, in_out, a);
        for &b in &core.bands[cursors[a]..end] {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                core.extra[dst..dst + span].fill(bcode);
            }
            reader.wire(&mut core.edges[dst..dst + span], pack);
            k = bend;
        }
    }
    (bits, wide)
}

#[inline(always)]
fn compact_out_q_len(n: usize) -> usize {
    // 240 ranks per 512 B chunk: ~2.13 B/retained-row + up to 256 partial chunks (~128 KiB).
    // At m1 <= 0.20*n (~180k rows), ~450 KiB suffices with zero overflow chunks; ovf handles larger m1.
    let target = (n / 2).max(256 * FBYTES).min(n + INLINE + FBYTES);
    (target / FBYTES).max(1) * FBYTES
}

/// Stage A (`v5a` / `v5b`): scans `records` via `maximal` with compact 240/256 OutQ.
#[allow(clippy::too_many_arguments)]
pub fn run_protected_open_records(
    core: &mut OpenCore,
    fast_spill: &mut FastSpill,
    out_q_buf: &mut Vec<u8>,
    records: &[u16],
    n: u32,
    p: u32,
    l3: u32,
    r3: u32,
    limit: u32,
) -> ProtectedMeta {
    let t0 = Instant::now();
    let need_out = compact_out_q_len(n as usize);
    out_q_buf.resize(need_out, 0);
    let mut pass = ProtectedFastPass {
        queues: FastQueuesExact::new(&mut out_q_buf[..need_out], fast_spill),
        edges: &mut core.edges,
        ns: 0,
        f: First::default(),
        l3,
        r3,
        p,
        limit,
        a_lo: 0,
        a_lo_set: false,
    };
    maximal(records, |c, pos, width| {
        pass.take(c, pos, width);
    });
    let ns = pass.ns;
    let a_lo = pass.a_lo;
    let f = pass.f;
    let heads = pass.queues.heads;
    let in_out = pass.queues.in_out;
    let t1 = Instant::now();
    let cursors = finish_a6b_open(core, ns, n, &f);
    let peak_induce = need_out
        + fast_spill.len_bytes()
        + core.edges.len() * 4
        + core.bands.len() * 8
        + core.spelling.len()
        + core.inline16.len() * INLINE
        + core.lens.len()
        + core.stack.len() * 4;
    let t2 = Instant::now();
    let (bits, wide) = wire_fast_outq(
        core,
        fast_spill,
        &out_q_buf[..need_out],
        &heads,
        in_out,
        &cursors,
        f.m as usize,
    );
    fast_spill.clear_dead();
    core.bands.clear();
    core.stack.clear();
    let t3 = Instant::now();
    ProtectedMeta {
        m1: f.m,
        a_lo,
        a_len: r3 - l3,
        mark_1: f.mark,
        ns,
        bits,
        wide,
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        induce_ns: t2.duration_since(t1).as_nanos() as u64,
        wire_ns: t3.duration_since(t2).as_nanos() as u64,
        peak_stage_a_bytes: peak_induce,
    }
}

/// Stage A (`v5c` / `v5d` / `v5e`): fused with already-extracted `(run_pos, run_byte, r)` + compact
/// 240/256 OutQ, with optional unpacked SoA endpoint elimination (`use_soa`).
#[allow(clippy::too_many_arguments)]
pub fn run_protected_open_fast_outq(
    core: &mut OpenCore,
    fast_spill: &mut FastSpill,
    soa: Option<&mut SoaEndpointScratch>,
    out_q_buf: &mut Vec<u8>,
    run_pos: &[u32],
    run_byte: &[u8],
    r: usize,
    n: u32,
    p: u32,
    l3: u32,
    r3: u32,
    limit: u32,
) -> ProtectedMeta {
    let t0 = Instant::now();
    let need_out = compact_out_q_len(n as usize);
    out_q_buf.resize(need_out, 0);
    let mut pass = ProtectedFastPass {
        queues: FastQueuesExact::new(&mut out_q_buf[..need_out], fast_spill),
        edges: &mut core.edges,
        ns: 0,
        f: First::default(),
        l3,
        r3,
        p,
        limit,
        a_lo: 0,
        a_lo_set: false,
    };
    let mut pos = 0u32;
    for j in 0..r {
        let end = run_pos[j + 1];
        let c = run_byte[j];
        pass.take(c, pos, end - pos);
        pos = end;
    }
    let ns = pass.ns;
    let a_lo = pass.a_lo;
    let f = pass.f;
    let heads = pass.queues.heads;
    let in_out = pass.queues.in_out;
    let t1 = Instant::now();
    let (cursors, induce_work_bytes) = if let Some(soa_sc) = soa {
        finish_a6b_soa(core, soa_sc, ns, n, &f)
    } else {
        let c = finish_a6b_open(core, ns, n, &f);
        (c, core.edges.len() * 4)
    };
    let peak_induce = need_out
        + fast_spill.len_bytes()
        + induce_work_bytes
        + core.bands.len() * 8
        + core.spelling.len()
        + core.inline16.len() * INLINE
        + core.lens.len()
        + core.stack.len() * 4;
    let t2 = Instant::now();
    let (bits, wide) = wire_fast_outq(
        core,
        fast_spill,
        &out_q_buf[..need_out],
        &heads,
        in_out,
        &cursors,
        f.m as usize,
    );
    fast_spill.clear_dead();
    core.bands.clear();
    core.stack.clear();
    let t3 = Instant::now();
    ProtectedMeta {
        m1: f.m,
        a_lo,
        a_len: r3 - l3,
        mark_1: f.mark,
        ns,
        bits,
        wide,
        pass1_ns: t1.duration_since(t0).as_nanos() as u64,
        induce_ns: t2.duration_since(t1).as_nanos() as u64,
        wire_ns: t3.duration_since(t2).as_nanos() as u64,
        peak_stage_a_bytes: peak_induce,
    }
}

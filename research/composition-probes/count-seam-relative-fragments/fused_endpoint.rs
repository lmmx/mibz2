#![forbid(unsafe_code)]
#![allow(dead_code)]

use crate::counts::CountCandidate;
use crate::crc_combine::{
    combine_state, extend_byte, extend_repeat, fold_contiguous, zero_crc, CarryFold,
};
use crate::csrf::{CsrfError, DeliveryOp, SegPiece, SegmentDesc};
use mibz2::{crc, Kernels};
use std::time::Duration;

pub const LIMIT: u32 = 16;
const STRIDE_ANCHORS: usize = 16;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const MAX_TAILS: usize = STRIDE_ANCHORS * SLAB;

/// OpenCells two-tier admission constants matching `src/open.rs`.
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

/// OutQ constants matching `src/open/outq.rs`.
const CHUNK: usize = 512;
const STRIDE: usize = 528;
const BYTES_PER_CHUNK: usize = 2 * STRIDE;
const EPOCH: u32 = 1 << 16;
const NONE: u32 = u32::MAX;

/// Endpoint induction constants matching `src/open/endpoint.rs`.
const NARROW_NODES: usize = 1 << 16;
const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

/// Exact nanosecond thread CPU time from `/proc/thread-self/schedstat` field 1.
/// Yields once so the kernel flushes the current tick's `sum_exec_runtime`.
#[inline]
pub fn thread_cpu_ns() -> u64 {
    std::thread::yield_now();
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

#[derive(Clone, Copy, Debug)]
struct DiagRun {
    start: u32,
    len: u32,
    before: u32,
}

#[derive(Clone, Copy, Debug)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Self {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Band {
    end: u32,
    dst: u32,
    code: u32,
}

#[derive(Clone, Copy, Debug)]
struct CountTag {
    node: u32,
    off: u32,
    rep_byte: u8,
}

#[derive(Clone, Copy, Debug)]
struct NodeTag {
    node: u32,
    /// Anchor segment id (0..num_segs), or u16::MAX if count-only.
    seg_id: u16,
    /// Range in `count_tags` sorted by `(node, off)`.
    cnt_start: u32,
    cnt_len: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FusedStats {
    pub thick_cands: usize,
    pub thin_cands: usize,
    pub max_thick_hops: u32,
    pub multi_count_words: usize,
    pub num_segments: usize,
    pub num_pieces: usize,
    pub accepted_counts: usize,
    pub suppressed_counts: usize,
    pub ambig_seam_counts: usize,
    pub bytes_with_targets: usize,
    pub hist_ns: u64,
    pub pass1_ns: u64,
    pub targets_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
    pub emit_ns: u64,
    pub settle_ns: u64,
}

#[inline]
pub fn open_cap(records_len: usize, n: usize, p: u32) -> Option<(u32, usize)> {
    if n < 4096 || n > 900_000 || p as usize >= n {
        return None;
    }
    if records_len * 64 >= n && records_len * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some((u32::MAX, usize::MAX))
    } else if records_len * 64 >= n && records_len * OPEN_BAND.1 < n * OPEN_BAND.0 {
        let m_cap = DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32);
        Some((m_cap, DENSE_STRIPS))
    } else {
        None
    }
}

#[inline]
fn records_injective(records: &[u16]) -> bool {
    let mut bad = false;
    for (&a, &b) in records.iter().zip(&records[records.len().min(1)..]) {
        bad |= ((a ^ b) < 0x100) & ((a & 0xFF) != 127);
    }
    !bad
}

#[inline]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0u32;
    counts.map(|w| {
        let s = total;
        total += w;
        s
    })
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut b = [0u8; INLINE];
    b[0..4].copy_from_slice(&start.to_le_bytes());
    b[4..8].copy_from_slice(&(end - start).to_le_bytes());
    b
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let l = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[s..s + l]
}

// ============================================================================
// OutQ (safe port of `src/open/outq.rs` Slot8 / OutQMeta / ReaderOf)
// ============================================================================

#[derive(Default)]
struct Spill {
    ovf: Vec<u8>,
    next: Vec<u32>,
    cuts: Vec<[u32; 256]>,
}

#[derive(Clone, Copy)]
struct Heads {
    heads: [u32; 256],
    in_out: u32,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Slot8 {
    cur: u32,
    end: u32,
}

#[inline(always)]
fn write_up_to_4(dst: &mut [u8], mut v: u16) {
    let mut it = dst.chunks_exact_mut(2);
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

#[inline(always)]
fn write_iota16(dst: &mut [u8], lo: u16) {
    let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
    for (d, v) in dst.chunks_exact_mut(2).zip(iota) {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

struct OutQMeta<'a> {
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    ovf_fill: [u32; 256],
    cap_thin: [u32; 256],
    limit: u32,
    over: bool,
}

impl<'a> OutQMeta<'a> {
    fn new(out_len: usize, spill: &'a mut Spill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Self {
            in_out: (out_len / BYTES_PER_CHUNK) as u32,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    fn thin_of(&self, slots: &[Slot8; 256], a: usize) -> u32 {
        let s = slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    fn all_thin(&self, slots: &[Slot8; 256]) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(slots, a))
    }

    fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    fn take_chunk(&mut self, slots: &mut [Slot8; 256], a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * BYTES_PER_CHUNK;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * BYTES_PER_CHUNK) as u32;
            slots[a] = Slot8 {
                cur: base,
                end: base + (2 * CHUNK) as u32,
            };
            self.cap_thin[a] += CHUNK as u32;
        } else {
            slots[a] = Slot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(
        &mut self,
        out: &mut [u8],
        slots: &mut [Slot8; 256],
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == NONE {
                    CHUNK
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                CHUNK - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == CHUNK {
                self.take_chunk(slots, a);
            }
            let s = slots[a];
            let lo = m & (EPOCH - 1);
            if s.end != 0 {
                let rem = (s.end - s.cur) >> 1;
                let take = left.min(rem).min(EPOCH - lo).min(4);
                let cur = s.cur as usize;
                let dst = &mut out[cur..cur + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                slots[a].cur = s.cur + 2 * take;
                m += take;
                left -= take;
            } else {
                let f = self.ovf_fill[a] as usize;
                let take = left.min((CHUNK - f) as u32).min(EPOCH - lo).min(4);
                let id = self.tails[a];
                let base = (id - self.in_out) as usize * BYTES_PER_CHUNK + 2 * f;
                let dst = &mut self.spill.ovf[base..base + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
                m += take;
                left -= take;
            }
            if m % EPOCH == 0 {
                let cut = self.all_thin(slots);
                self.spill.cuts.push(cut);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct CursorState<'a> {
    cur: &'a [u8],
    id: u32,
    at_end: usize,
    read_end: u32,
    epoch: u32,
    cut: u32,
}

#[inline(always)]
fn cursor_init<'a>(out: &'a [u8], spill: &'a Spill, heads: &Heads, a: usize) -> CursorState<'a> {
    let id = heads.heads[a];
    let cut = spill.cuts.first().map_or(u32::MAX, |c| c[a]);
    if id == NONE {
        return CursorState {
            cur: &[],
            id,
            at_end: 0,
            read_end: 0,
            epoch: 0,
            cut,
        };
    }
    let mut epoch = 0u32;
    let mut cur_cut = cut;
    while cur_cut == 0 {
        epoch += 1;
        cur_cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
    }
    let take = CHUNK.min(cur_cut as usize);
    let chunk: &'a [u8] = if id < heads.in_out {
        let base = id as usize * BYTES_PER_CHUNK;
        &out[base..base + 2 * take]
    } else {
        let base = (id - heads.in_out) as usize * BYTES_PER_CHUNK;
        &spill.ovf[base..base + 2 * take]
    };
    CursorState {
        cur: chunk,
        id,
        at_end: take,
        read_end: take as u32,
        epoch,
        cut: cur_cut,
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn cursor_refill<'a>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    mut id: u32,
    mut at: usize,
    read: u32,
    mut epoch: u32,
    mut cut: u32,
) -> CursorState<'a> {
    while read == cut {
        epoch += 1;
        cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
    }
    if at == CHUNK {
        id = spill.next[id as usize];
        at = 0;
    }
    let take = (CHUNK - at).min((cut - read) as usize);
    let chunk: &'a [u8] = if id < in_out {
        let base = id as usize * BYTES_PER_CHUNK + 2 * at;
        &out[base..base + 2 * take]
    } else {
        let base = (id - in_out) as usize * BYTES_PER_CHUNK + 2 * at;
        &spill.ovf[base..base + 2 * take]
    };
    CursorState {
        cur: chunk,
        id,
        at_end: at + take,
        read_end: read + take as u32,
        epoch,
        cut,
    }
}

#[inline(always)]
fn fill_fwd_8(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 16] = src[..16].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_fwd_4(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_fwd_overlap(dst: &mut [u32], src: &[u8], hi: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_8(&mut dst[i..i + 8], &src[2 * i..2 * i + 16], hi);
            i += 8;
        }
        fill_fwd_8(&mut dst[limit..n], &src[2 * limit..2 * n], hi);
    } else if n >= 4 {
        fill_fwd_4(&mut dst[0..4], &src[0..8], hi);
        let tail = n - 4;
        fill_fwd_4(&mut dst[tail..n], &src[2 * tail..2 * n], hi);
    } else if n >= 2 {
        dst[0] = hi | u32::from(u16::from_le_bytes([src[0], src[1]]));
        dst[1] = hi | u32::from(u16::from_le_bytes([src[2], src[3]]));
        if n == 3 {
            dst[2] = hi | u32::from(u16::from_le_bytes([src[4], src[5]]));
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(u16::from_le_bytes([src[0], src[1]]));
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_slow<'a>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    mut st: CursorState<'a>,
    mut dst: &mut [u32],
    pack: u32,
) -> CursorState<'a> {
    while !dst.is_empty() {
        if st.cur.is_empty() {
            st = cursor_refill(
                out,
                spill,
                in_out,
                a,
                st.id,
                st.at_end,
                st.read_end,
                st.epoch,
                st.cut,
            );
        }
        let avail = st.cur.len() / 2;
        let take = dst.len().min(avail);
        let (src, rest) = st.cur.split_at(take * 2);
        st.cur = rest;
        let (d, drest) = dst.split_at_mut(take);
        fill_fwd_overlap(d, src, pack | (st.epoch << 16));
        dst = drest;
    }
    st
}

struct Reader<'a> {
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    st: CursorState<'a>,
}

impl<'a> Reader<'a> {
    #[inline(always)]
    fn new(out: &'a [u8], spill: &'a Spill, heads: &Heads, a: usize) -> Self {
        Self {
            out,
            spill,
            in_out: heads.in_out,
            a,
            st: cursor_init(out, spill, heads, a),
        }
    }

    #[inline(always)]
    fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let bytes_need = dst.len() * 2;
        if bytes_need <= self.st.cur.len() {
            let (src, rest) = self.st.cur.split_at(bytes_need);
            self.st.cur = rest;
            fill_fwd_overlap(dst, src, pack | (self.st.epoch << 16));
        } else {
            self.st = wire_fwd_slow(
                self.out,
                self.spill,
                self.in_out,
                self.a,
                self.st,
                dst,
                pack,
            );
        }
    }
}

// ============================================================================
// Endpoint Induction (safe port of `src/open/endpoint.rs`)
// ============================================================================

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

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[cold]
#[inline(never)]
fn grow_arena(a: &mut Vec<u32>, need: usize) {
    a.resize(need.max(2 * a.len()), 0);
}

struct Elim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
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

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0u32, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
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

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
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
    fn insert(&mut self, at: u32, id: u32, side: usize) {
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
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left, right) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.len(left) + self.len(right)
        };
        let rule = if len < INLINE as u32 {
            let bytes = self.short_payload(left)
                | (self.short_payload(right) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left, right, len, u32::MAX]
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

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32) -> bool {
        let mut left = *remaining;
        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word(x), q);
                    let word = self.join(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word(y), q);
                    let word = self.join(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            left -= w;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let word = self.join(self.word(x), self.word(y));
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        };
        *remaining = left;
        done
    }

    fn inline_word(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE], u8) {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let mut bytes = self.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            (bytes, (height + 1) as u8)
        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (long_slot(start, spelling.len() as u32), LONG)
        }
    }

    fn append(&mut self, word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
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
                    rule[3] = 0x8000_0000 | dest.len() as u32;
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + rule[2] as usize);
                }
            }
        }
    }
}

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

struct Dictionary<'a> {
    pairs: &'a mut [u32],
    contents: &'a mut [u32],
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl Dictionary<'_> {
    fn code<L: Links>(&mut self, e: &mut Elim<L>, handle: u32, byte: u8) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot] == key {
            return self.pairs[slot + 1];
        }
        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                long_word(&self.inline16[old], self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };
        let code = if same {
            if len == LONG {
                if memoized {
                    self.spelling.truncate(start);
                } else {
                    self.spelling.pop();
                }
            }
            old as u32
        } else {
            let code = self.insert(entry, len);
            self.contents[index] = code;
            code
        };
        self.pairs[slot] = key;
        self.pairs[slot + 1] = code;
        code
    }

    fn insert(&mut self, entry: [u8; INLINE], len: u8) -> u32 {
        let code = self.lens.len() as u32;
        self.inline16.push(entry);
        self.lens.push(len);
        code
    }
}

fn begin_inline(extra: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    inline16.reserve(256 + extra);
    lens.reserve(256 + extra);
    for b in 0..256u16 {
        let mut w = [0u8; INLINE];
        w[0] = b as u8;
        inline16.push(w);
        lens.push(1);
    }
}

// ============================================================================
// Fused Pass 1 State (OutQ + StripState + Monotonic F-bucket DiagRuns)
// ============================================================================

struct StripState<'a> {
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    thick: [u32; 256],
    thick_rows: [u32; 256],
    mark: u32,
    mark_byte: u8,
}

impl StripState<'_> {
    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn push_strip(&mut self, c: u8, x: u32, w: u32, thin_a: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                self.grow_edges(at);
            }
            self.edges[at..at + 3].copy_from_slice(&[
                x,
                thin_a + self.thick_rows[a],
                (w << 8) | u32::from(c),
            ]);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
    }
}

struct DiagCollector<'a> {
    col: &'a [u32; 257],
    diag_runs: &'a mut [Vec<DiagRun>],
    before_bucket: [u32; 256],
    cur_f: usize,
    cur_hi: u32,
    diag_seen: u32,
}

impl<'a> DiagCollector<'a> {
    fn new(col: &'a [u32; 257], diag_runs: &'a mut [Vec<DiagRun>]) -> Self {
        for v in diag_runs.iter_mut() {
            v.clear();
        }
        let mut cur_f = 0usize;
        while cur_f < 255 && col[cur_f + 1] == 0 {
            cur_f += 1;
        }
        Self {
            col,
            diag_runs,
            before_bucket: [0; 256],
            cur_f,
            cur_hi: col[cur_f + 1],
            diag_seen: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn push_fast(&mut self, a: usize, pos: u32, w: u32) {
        self.diag_runs[a].push(DiagRun {
            start: pos,
            len: w,
            before: self.diag_seen,
        });
        self.diag_seen += w;
    }

    #[cold]
    #[inline(never)]
    fn cross_bucket(
        &mut self,
        a: usize,
        pos: u32,
        w: u32,
        slots: &[Slot8; 256],
        meta: &OutQMeta<'_>,
        st: &StripState<'_>,
    ) {
        let end = pos + w;
        if end > self.col[a] && pos < self.col[a + 1] {
            let before_a = meta.thin_of(slots, a) + st.thick_rows[a];
            self.diag_runs[a].push(DiagRun {
                start: pos,
                len: w,
                before: before_a,
            });
        }
        while self.cur_f < 255 && end > self.cur_hi {
            self.cur_f += 1;
            let b_start = self.col[self.cur_f];
            let base = meta.thin_of(slots, self.cur_f) + st.thick_rows[self.cur_f];
            self.before_bucket[self.cur_f] = if a == self.cur_f {
                base + (b_start - pos)
            } else {
                base
            };
            self.cur_hi = self.col[self.cur_f + 1];
        }
        let base_cur = meta.thin_of(slots, self.cur_f) + st.thick_rows[self.cur_f];
        self.diag_seen = if a == self.cur_f {
            base_cur + w
        } else {
            base_cur
        };
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick_fused<const COLLECT_DIAG: bool>(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_>,
    st: &mut StripState<'_>,
    diag: &mut DiagCollector<'_>,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32, bool) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
    }
    let mut crossed = false;
    if COLLECT_DIAG {
        let end = pos + width;
        if end <= diag.cur_hi {
            if a == diag.cur_f {
                diag.diag_runs[a].push(DiagRun {
                    start: pos,
                    len: width,
                    before: diag.diag_seen,
                });
                diag.diag_seen += width;
            }
        } else {
            diag.cross_bucket(a, pos, width, slots, meta, st);
            crossed = true;
        }
    }
    let thin_a = meta.thin_of(slots, a);
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        meta.push_slow(out, slots, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = meta.thin_of(slots, a);
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
        }
    }
    (i, m, pos + width, crossed)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8_fused<
    const NO_MARK: bool,
    const NO_EPOCH: bool,
    const COLLECT_DIAG: bool,
    const NO_CROSS: bool,
>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_>,
    st: &mut StripState<'_>,
    diag: &mut DiagCollector<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    let cur_f = diag.cur_f;
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if COLLECT_DIAG {
                if NO_CROSS {
                    if a == cur_f {
                        diag.push_fast(a, pos, w);
                    }
                } else {
                    let end = pos + w;
                    if end <= diag.cur_hi {
                        if a == diag.cur_f {
                            diag.push_fast(a, pos, w);
                        }
                    } else {
                        diag.cross_bucket(a, pos, w, slots, meta, st);
                    }
                }
            }
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            let crossed;
            (i, m, pos, crossed) = take_thick_fused::<COLLECT_DIAG>(
                records, i, rec, w, a, p, out, slots, meta, st, diag, m, pos,
            );
            if COLLECT_DIAG && NO_CROSS && crossed {
                break;
            }
        }
    }
    (i, m, pos)
}

#[inline]
fn rank_diag(runs: &[DiagRun], before_bucket: u32, y: u32) -> u32 {
    let idx = runs.partition_point(|r| r.start < y);
    if idx == 0 {
        before_bucket
    } else {
        let r = &runs[idx - 1];
        r.before + r.len.min(y - r.start)
    }
}

#[inline]
fn select_diag(runs: &[DiagRun], k: u32) -> u32 {
    let idx = runs.partition_point(|r| r.before + r.len <= k);
    let r = &runs[idx];
    r.start + (k - r.before)
}

// ============================================================================
// Fused Endpoint + CSRF Worker
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EmitMode {
    /// Direct 4-lane emission into 16 segment buffers + L2-hot per-segment zero_crc.
    CsrfSeg,
    /// 4-lane 4 KiB L1d-hot lane slabs + incremental L1d-hot CRC on each 4 KiB flush -> 16 seg bufs.
    CsrfL1Slab,
}

#[derive(Default)]
pub struct FusedEndpointWorker {
    // OutQ scratch buffer (dead after wire_fwd_edges)
    outq_buf: Vec<u8>,
    spill: Spill,
    // Endpoint + Open graph buffers
    edges: Vec<u32>,
    extra: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    ep_stack: Vec<u32>,
    // Fused sparse diagonal count scratch
    diag_runs: Vec<Vec<DiagRun>>,
    thin_targets: Vec<Vec<u32>>,
    thick_cands: Vec<(u32, u8)>,
    strip_thick_after: Vec<u32>,
    strip_dir: Vec<u32>,
    work_stack: Vec<(u32, u32, u32, u8)>,
    thick_prefix_tmp: Vec<u32>,
    count_tags: Vec<CountTag>,
    node_tags: Vec<NodeTag>,
    // Segment / piece / delivery state
    seg_start_nodes: Vec<u32>,
    seg_start_tag_idx: Vec<usize>,
    pub frag_bufs: Vec<Vec<u8>>,
    pub segments: Vec<SegmentDesc>,
    pub pieces: Vec<SegPiece>,
    pub ops: Vec<DeliveryOp>,
    pub contig_out: Vec<u8>,
    // Dense control (`lanes.rs`) arena scratch
    dense_slabs: Vec<Box<[u8; SLAB]>>,
    dense_chunk_seg: Vec<u8>,
    dense_tails: Vec<u8>,
    dense_order: Vec<u16>,
    dense_visited: Vec<bool>,
    // L1-slab CSRF lane slabs (4 * 4 KiB = 16 KiB)
    csrf_slabs: Vec<Box<[u8; SLAB]>>,
    // Non-Open fallback (forward Psi)
    psi: Vec<u32>,
}

impl FusedEndpointWorker {
    pub fn new() -> Self {
        Self {
            diag_runs: vec![Vec::new(); 256],
            thin_targets: vec![Vec::new(); 256],
            ..Self::default()
        }
    }

    fn ensure_init(&mut self) {
        if self.diag_runs.len() != 256 {
            self.diag_runs = vec![Vec::new(); 256];
            self.thin_targets = vec![Vec::new(); 256];
        }
    }

    fn ensure_frag_bufs(&mut self, need: usize) {
        if self.frag_bufs.len() < need {
            self.frag_bufs.resize_with(need, Vec::new);
        }
    }

    fn take_csrf_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.csrf_slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_csrf_slab(&mut self, b: Box<[u8; SLAB]>) {
        self.csrf_slabs.push(b);
    }

    fn take_dense_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.dense_slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_dense_slab(&mut self, b: Box<[u8; SLAB]>) {
        self.dense_slabs.push(b);
    }

    #[inline]
    fn lookup_node_tag(&self, node: u32) -> &NodeTag {
        let idx = self
            .node_tags
            .binary_search_by_key(&node, |t| t.node)
            .expect("tagged node must exist");
        &self.node_tags[idx]
    }

    /// Build unmodified Open graph with optional fused diagonal count discovery (`COLLECT_DIAG`).
    /// When `counts_opt` is `Some(c)`, uses already-paid MTF byte histogram (`FUSED-HIST`).
    /// When `counts_opt` is `None`, explicitly pays 1-pass histogram over `records` (`PAID-HIST`).
    #[allow(clippy::too_many_arguments)]
    fn build_open_graph<const COLLECT_DIAG: bool>(
        &mut self,
        records: &[u16],
        counts_opt: Option<&[u32; 256]>,
        n: u32,
        p: u32,
        m_cap: u32,
        strips_cap: usize,
        stats: &mut FusedStats,
        time_stages: bool,
    ) -> Option<(u32, u32, u32, bool)> {
        self.ensure_init();
        let t_hist = if time_stages {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let col = if COLLECT_DIAG {
            let counts = match counts_opt {
                Some(c) => *c,
                None => {
                    let mut c = [0u32; 256];
                    for &rec in records {
                        c[(rec >> 8) as usize] += u32::from(rec & 0xFF);
                    }
                    c
                }
            };
            let mut col = [0u32; 257];
            for a in 0..256 {
                col[a + 1] = col[a] + counts[a];
            }
            col
        } else {
            [0u32; 257]
        };
        if let Some(t) = t_hist {
            stats.hist_ns += t.elapsed().as_nanos() as u64;
        }

        let t_p1 = if time_stages {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let out_need = (n as usize + INLINE).max(2 * BYTES_PER_CHUNK);
        if self.outq_buf.len() < out_need {
            self.outq_buf.resize(out_need, 0);
        }
        let injective = records_injective(records);
        let mut slots = [Slot8::default(); 256];
        let mut meta = OutQMeta::new(out_need, &mut self.spill, m_cap);
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: strips_cap,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
        };
        let mut diag = DiagCollector::new(&col, &mut self.diag_runs);

        let (m, mark) = if injective {
            const BATCH: usize = 256;
            let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
            let total_recs = records.len();
            while i < total_recs {
                let end_i = (i + BATCH).min(total_recs);
                let chunk_recs = (end_i - i) as u32;
                let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
                let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
                let no_cross =
                    !COLLECT_DIAG || (pos < diag.cur_hi && (diag.cur_hi - pos) >= chunk_recs * 127);
                (i, m, pos) = match (no_mark, no_epoch, no_cross) {
                    (true, true, true) => {
                        process_chunk_slot8_fused::<true, true, COLLECT_DIAG, true>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (true, true, false) => {
                        process_chunk_slot8_fused::<true, true, COLLECT_DIAG, false>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (true, false, true) => {
                        process_chunk_slot8_fused::<true, false, COLLECT_DIAG, true>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (true, false, false) => {
                        process_chunk_slot8_fused::<true, false, COLLECT_DIAG, false>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (false, true, true) => {
                        process_chunk_slot8_fused::<false, true, COLLECT_DIAG, true>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (false, true, false) => {
                        process_chunk_slot8_fused::<false, true, COLLECT_DIAG, false>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (false, false, true) => {
                        process_chunk_slot8_fused::<false, false, COLLECT_DIAG, true>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                    (false, false, false) => {
                        process_chunk_slot8_fused::<false, false, COLLECT_DIAG, false>(
                            records,
                            i,
                            end_i,
                            p,
                            &mut self.outq_buf[..out_need],
                            &mut slots,
                            &mut meta,
                            &mut st,
                            &mut diag,
                            m,
                            pos,
                        )
                    }
                };
            }
            (m, st.mark)
        } else {
            // Generic maximal-run Pass 1 for synthetic/non-injective records
            let mut i = 0usize;
            let mut pos = 0u32;
            let mut m = 0u32;
            while i < records.len() {
                let c = (records[i] >> 8) as usize;
                let mut w = u32::from(records[i] & 0xFF);
                i += 1;
                while i < records.len() && (records[i] >> 8) as usize == c {
                    w += u32::from(records[i] & 0xFF);
                    i += 1;
                }
                if COLLECT_DIAG {
                    let end = pos + w;
                    if end <= diag.cur_hi {
                        if c == diag.cur_f {
                            diag.diag_runs[c].push(DiagRun {
                                start: pos,
                                len: w,
                                before: diag.diag_seen,
                            });
                            diag.diag_seen += w;
                        }
                    } else {
                        diag.cross_bucket(c, pos, w, &slots, &meta, &st);
                    }
                }
                if w <= LIMIT {
                    if p.wrapping_sub(pos) < w {
                        st.mark = m + (p - pos);
                        st.mark_byte = c as u8;
                    }
                    meta.push_slow(&mut self.outq_buf[..out_need], &mut slots, c, m, w);
                    m += w;
                } else {
                    let thin_a = meta.thin_of(&slots, c);
                    if p.wrapping_sub(pos) >= w {
                        st.push_strip(c as u8, pos, w, thin_a);
                    } else {
                        let end = pos + w;
                        if pos < p {
                            st.push_strip(c as u8, pos, p - pos, thin_a);
                        }
                        st.mark = m;
                        st.mark_byte = c as u8;
                        meta.push_slow(&mut self.outq_buf[..out_need], &mut slots, c, m, 1);
                        m += 1;
                        if p + 1 < end {
                            let thin_a2 = meta.thin_of(&slots, c);
                            st.push_strip(c as u8, p + 1, end - p - 1, thin_a2);
                        }
                    }
                }
                pos += w;
            }
            (m, st.mark)
        };

        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over;
        let ns = st.ns;
        let thick = st.thick;
        let thick_rows = st.thick_rows;
        let before_bucket = diag.before_bucket;
        if let Some(t) = t_p1 {
            stats.pass1_ns += t.elapsed().as_nanos() as u64;
        }
        if over || m == 0 || m > m_cap || ns > strips_cap {
            return None;
        }

        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        let first = starts(all);
        let strip_start = starts(thick);
        let mut write = strip_start;

        let most = 3 * ns + 3;
        let use_wide_links = most > NARROW_NODES;
        let stride = if use_wide_links {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        let need = (4 * ns + (stride + RULE) * most).max(m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }

        {
            let (strips_raw, rest) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }

        // Stage 2 (if COLLECT_DIAG): Resolve I(a^4) -> thin_targets[a] and thick_cands -> coalesced interval backtrace!
        self.count_tags.clear();
        if COLLECT_DIAG {
            let t_tgt = if time_stages {
                Some(std::time::Instant::now())
            } else {
                None
            };
            self.thick_cands.clear();
            let mut active_bytes = 0usize;
            for a in 0..256 {
                self.thin_targets[a].clear();
                let runs = &self.diag_runs[a];
                if runs.is_empty() {
                    continue;
                }
                let lo0 = first[a];
                let hi0 = lo0 + all[a];
                let bb = before_bucket[a];
                let mut lo = lo0;
                let mut hi = hi0;
                for _ in 0..3 {
                    lo = lo0 + rank_diag(runs, bb, lo);
                    hi = lo0 + rank_diag(runs, bb, hi);
                    if lo == hi {
                        break;
                    }
                }
                if lo == hi {
                    continue;
                }
                active_bytes += 1;
                let s_begin = strip_start[a] as usize;
                let s_end = write[a] as usize;
                let s_cnt = s_end - s_begin;
                self.thick_prefix_tmp.clear();
                if s_cnt > 0 {
                    self.thick_prefix_tmp.reserve(s_cnt);
                    let mut acc = 0u32;
                    for k_i in s_begin..s_end {
                        let si = self.edges[3 * ns + k_i] as usize;
                        acc += self.edges[3 * si + 2] >> 8;
                        self.thick_prefix_tmp.push(acc);
                    }
                }
                for r0 in lo..hi {
                    let r1 = select_diag(runs, r0 - lo0);
                    let r2 = select_diag(runs, r1 - lo0);
                    let r3 = select_diag(runs, r2 - lo0);
                    let target_rank = r3 - lo0;
                    let target_to = lo0 + target_rank;
                    if s_cnt == 0 {
                        self.thin_targets[a].push(target_rank);
                    } else {
                        let (mut l, mut r_b) = (0usize, s_cnt);
                        while l < r_b {
                            let mid = (l + r_b) >> 1;
                            let si = self.edges[3 * ns + s_begin + mid] as usize;
                            if self.edges[3 * si + 1] <= target_to {
                                l = mid + 1;
                            } else {
                                r_b = mid;
                            }
                        }
                        if l > 0 {
                            let si = self.edges[3 * ns + s_begin + l - 1] as usize;
                            let s_to = self.edges[3 * si + 1];
                            let s_w = self.edges[3 * si + 2] >> 8;
                            if target_to < s_to + s_w {
                                let s_from = self.edges[3 * si];
                                let r4 = s_from + (target_to - s_to);
                                self.thick_cands.push((r4, a as u8));
                                continue;
                            }
                        }
                        let tb = if l == 0 {
                            0
                        } else {
                            self.thick_prefix_tmp[l - 1]
                        };
                        self.thin_targets[a].push(target_rank - tb);
                    }
                }
            }
            stats.bytes_with_targets += active_bytes;
            stats.thick_cands += self.thick_cands.len();

            if !self.thick_cands.is_empty() {
                // Build prefix sum of strip widths + 256-row L1d page directory (`strip_dir`).
                self.strip_thick_after.clear();
                self.strip_thick_after.reserve(ns);
                let mut acc = 0u32;
                for i in 0..ns {
                    acc += self.edges[3 * i + 2] >> 8;
                    self.strip_thick_after.push(acc);
                }
                let pages = ((n as usize) >> 8) + 2;
                self.strip_dir.clear();
                self.strip_dir.reserve(pages);
                let mut d_si = 0usize;
                for p_idx in 0..pages {
                    let x_page = (p_idx as u32) << 8;
                    while d_si < ns
                        && (self.edges[3 * d_si] + (self.edges[3 * d_si + 2] >> 8)) <= x_page
                    {
                        d_si += 1;
                    }
                    self.strip_dir.push(d_si as u32);
                }

                // Coalesce adjacent `thick_cands` into lockstep intervals `(x, len, hops=0, rep)`.
                self.work_stack.clear();
                for &(r4, rep) in &self.thick_cands {
                    if let Some(last) = self.work_stack.last_mut() {
                        if last.3 == rep && last.0 + last.1 == r4 {
                            last.1 += 1;
                            continue;
                        }
                    }
                    self.work_stack.push((r4, 1, 0, rep));
                }

                // Lockstep interval backtracer: moves entire contiguous runs through thick strips!
                while let Some((mut x, mut len, mut hops, rep)) = self.work_stack.pop() {
                    loop {
                        let mut si = self.strip_dir[(x >> 8) as usize] as usize;
                        while si < ns && (self.edges[3 * si] + (self.edges[3 * si + 2] >> 8)) <= x {
                            si += 1;
                        }
                        if si < ns && self.edges[3 * si] <= x {
                            let s_from = self.edges[3 * si];
                            let s_to = self.edges[3 * si + 1];
                            let s_end = s_from + (self.edges[3 * si + 2] >> 8);
                            let take = len.min(s_end - x);
                            if take < len {
                                self.work_stack.push((x + take, len - take, hops, rep));
                            }
                            x = s_to + (x - s_from);
                            len = take;
                            hops += 1;
                        } else {
                            let next_s_from = if si < ns { self.edges[3 * si] } else { n };
                            let take = len.min(next_s_from - x);
                            if take < len {
                                self.work_stack.push((x + take, len - take, hops, rep));
                            }
                            let tb = if si == 0 {
                                0
                            } else {
                                self.strip_thick_after[si - 1]
                            };
                            let u0 = x - tb;
                            stats.max_thick_hops = stats.max_thick_hops.max(hops);
                            for d in 0..take {
                                self.count_tags.push(CountTag {
                                    node: u0 + d,
                                    off: hops,
                                    rep_byte: rep,
                                });
                            }
                            break;
                        }
                    }
                }
            }
            if let Some(t) = t_tgt {
                stats.targets_ns += t.elapsed().as_nanos() as u64;
            }
        }

        // Stage 3: Unmodified Endpoint Induction (`INDUCE = true`)
        let t_ind = if time_stages {
            Some(std::time::Instant::now())
        } else {
            None
        };
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let cursors = if use_wide_links {
            self.induced_with::<Wide>(ns, n, m, &thin, most)
        } else {
            self.induced_with::<Narrow>(ns, n, m, &thin, most)
        };
        if let Some(t) = t_ind {
            stats.induce_ns += t.elapsed().as_nanos() as u64;
        }

        // Stage 4: Forward wiring + zero-cost thin-target harvest
        let t_wire = if time_stages {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let bits = (u32::BITS - (m.saturating_sub(1)).leading_zeros()).max(1);
        // Reserve bit 31 for TAG when !wide so 4-lane emission engages cleanly
        let wide = self.lens.len() - 1 > ((u32::MAX >> 1) >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        let mask = if wide { u32::MAX } else { (1u32 << bits) - 1 };

        let mut k = 0u32;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            let bslice = &self.bands[cursors[a]..end];
            if bslice.is_empty() {
                continue;
            }
            let mut queue = Reader::new(&self.outq_buf[..out_need], &self.spill, &heads, a);
            if !COLLECT_DIAG || self.thin_targets[a].is_empty() {
                for &b in bslice {
                    let bend = b.end;
                    let span = (bend - k) as usize;
                    let dst = b.dst as usize;
                    let bcode = b.code;
                    let pack = if wide { 0 } else { bcode << bits };
                    if wide {
                        self.extra[dst..dst + span].fill(bcode);
                    }
                    queue.wire(&mut self.edges[dst..dst + span], pack);
                    k = bend;
                }
            } else {
                let targets = &self.thin_targets[a];
                stats.thin_cands += targets.len();
                let mut ti = 0usize;
                let thin_start = k;
                for &b in bslice {
                    let bend = b.end;
                    let span = (bend - k) as usize;
                    let dst = b.dst as usize;
                    let bcode = b.code;
                    let pack = if wide { 0 } else { bcode << bits };
                    if wide {
                        self.extra[dst..dst + span].fill(bcode);
                    }
                    queue.wire(&mut self.edges[dst..dst + span], pack);
                    let band_start = k - thin_start;
                    let band_end = bend - thin_start;
                    while ti < targets.len() && targets[ti] < band_end {
                        let off_in_band = (targets[ti] - band_start) as usize;
                        let node = self.edges[dst + off_in_band] & mask;
                        self.count_tags.push(CountTag {
                            node,
                            off: 0,
                            rep_byte: a as u8,
                        });
                        ti += 1;
                    }
                    k = bend;
                }
                debug_assert_eq!(ti, targets.len());
            }
        }
        if let Some(t) = t_wire {
            stats.wire_ns += t.elapsed().as_nanos() as u64;
        }

        Some((m, mark, bits, wide))
    }

    fn induced_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        most: usize,
    ) -> [usize; 256] {
        let (hdr, arena) = self.edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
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
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let mut remaining = n;
        let spirals = widest > CERTIFIED_WIDTH;
        while !if spirals {
            e.eliminate::<true>(&mut remaining)
        } else {
            e.eliminate::<false>(&mut remaining)
        } {
            let (base, top, nodes) = (e.base, e.top, e.nodes);
            grow_arena(&mut self.edges, 4 * ns + top + RULE);
            e = Elim {
                a: &mut self.edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        e.assign_bottom(m);

        const PAIR_WORDS: usize = 2 * 1024;
        const CACHE_WORDS: usize = PAIR_WORDS + 4096;
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let (header, arena) = self.edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(top);
        let cache = if header.len() >= CACHE_WORDS {
            header
        } else {
            tail
        };
        let (pairs, contents) = if cache.len() >= CACHE_WORDS {
            cache[..CACHE_WORDS].fill(0);
            cache[..CACHE_WORDS].split_at_mut(PAIR_WORDS)
        } else {
            (&mut [][..], &mut [][..])
        };
        let mut e = Elim::<L> {
            a: live,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
        begin_inline(
            if n >= 65_536 { 1536 } else { 0 },
            &mut self.inline16,
            &mut self.lens,
        );
        let mut dictionary = Dictionary {
            pairs,
            contents,
            inline16: &mut self.inline16,
            lens: &mut self.lens,
            spelling: &mut self.spelling,
            stack: &mut self.ep_stack,
        };
        let mut cursors = [0usize; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                let dst = e.bottom(id) + in_node;
                let code = dictionary.code(&mut e, node_word, a as u8);
                self.bands.push(Band {
                    end: k + width,
                    dst,
                    code,
                });
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        let _ = most;
        cursors
    }

    // ========================================================================
    // Tag Assembly (anchors + multi-offset count tags)
    // ========================================================================

    fn setup_csrf_tags(&mut self, m: u32, mark_node: u32, stats: &mut FusedStats) {
        self.count_tags.sort_unstable_by_key(|t| (t.node, t.off));
        self.node_tags.clear();

        // Group sorted `count_tags` by `node`.
        let mut i = 0usize;
        let mut mark_tag_idx = usize::MAX;
        while i < self.count_tags.len() {
            let node = self.count_tags[i].node;
            let start = i;
            i += 1;
            while i < self.count_tags.len() && self.count_tags[i].node == node {
                i += 1;
            }
            let len = i - start;
            if len > 1 {
                stats.multi_count_words += 1;
            }
            let seg_id = if node == mark_node {
                mark_tag_idx = self.node_tags.len();
                0u16
            } else {
                u16::MAX
            };
            self.node_tags.push(NodeTag {
                node,
                seg_id,
                cnt_start: start as u32,
                cnt_len: len as u16,
            });
        }
        if mark_tag_idx == usize::MAX {
            self.node_tags.push(NodeTag {
                node: mark_node,
                seg_id: 0,
                cnt_start: 0,
                cnt_len: 0,
            });
            self.node_tags.sort_unstable_by_key(|t| t.node);
        }

        self.seg_start_nodes.clear();
        self.seg_start_nodes.push(mark_node);
        if m >= 256 {
            for k_a in 1..STRIDE_ANCHORS {
                let mut cand = ((mark_node as u64
                    + (k_a as u64 * m as u64) / STRIDE_ANCHORS as u64)
                    % m as u64) as u32;
                let mut found_clean = false;
                for _ in 0..8 {
                    if self
                        .node_tags
                        .binary_search_by_key(&cand, |t| t.node)
                        .is_err()
                    {
                        found_clean = true;
                        break;
                    }
                    cand = (cand + 1) % m;
                }
                if found_clean {
                    let sid = self.seg_start_nodes.len() as u16;
                    self.seg_start_nodes.push(cand);
                    self.node_tags.push(NodeTag {
                        node: cand,
                        seg_id: sid,
                        cnt_start: 0,
                        cnt_len: 0,
                    });
                    self.node_tags.sort_unstable_by_key(|t| t.node);
                }
            }
        }

        self.seg_start_tag_idx.clear();
        for &sn in &self.seg_start_nodes {
            let idx = self
                .node_tags
                .binary_search_by_key(&sn, |t| t.node)
                .unwrap();
            self.seg_start_tag_idx.push(idx);
        }
        for t in &self.node_tags {
            self.edges[t.node as usize] |= TAG;
        }
    }

    // ========================================================================
    // Emitter A: `FUSED-CSRF-SLICE-SEG` (Direct 16 seg bufs + L2-hot zero_crc)
    // ========================================================================

    fn emit_csrf_seg(&mut self, bits: u32, wide: bool, k: Kernels) {
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        self.segments.resize(num_segs, SegmentDesc::default());
        self.pieces.clear();
        let mask = (1u32 << bits) - 1;

        struct LaneSeg {
            active: bool,
            sid: usize,
            node: u32,
            edge: u32,
            buf: Vec<u8>,
            pos: usize,
            delta_exp: isize,
            ambig_limit: usize,
            next_det_elig: usize,
            starts_at_count: bool,
            piece_buf_off: usize,
            piece_raw_start: usize,
            piece_is_ambig: bool,
            piece_rep: u8,
            piece_first: u8,
            piece_last_det_rel: u32,
            piece_det_acc: u32,
            piece_det_sup: u32,
            pieces: Vec<SegPiece>,
        }

        impl LaneSeg {
            #[inline(always)]
            fn push_bytes(&mut self, bytes: &[u8]) {
                let p = self.pos;
                let l = bytes.len();
                if p + l + INLINE > self.buf.len() {
                    self.buf
                        .resize((self.buf.len() * 2).max(p + l + INLINE + 4096), 0);
                }
                self.buf[p..p + l].copy_from_slice(bytes);
                self.pos = p + l;
            }

            #[inline(always)]
            fn push_repeat(&mut self, byte: u8, cnt: usize) {
                if cnt == 0 {
                    return;
                }
                let p = self.pos;
                if p + cnt + INLINE > self.buf.len() {
                    self.buf
                        .resize((self.buf.len() * 2).max(p + cnt + INLINE + 4096), 0);
                }
                self.buf[p..p + cnt].fill(byte);
                self.pos = p + cnt;
            }

            #[inline]
            fn close_piece(&mut self, cur_raw_pos: usize, k: Kernels) {
                let body = &self.buf[self.piece_buf_off..self.pos];
                let body_crc = zero_crc(body, k);
                self.pieces.push(SegPiece {
                    buf_off: self.piece_buf_off as u32,
                    body_len: body.len() as u32,
                    raw_len: (cur_raw_pos - self.piece_raw_start) as u32,
                    body_crc,
                    is_ambig_count: self.piece_is_ambig,
                    rep_byte: self.piece_rep,
                    first_byte: self.piece_first,
                    last_det_acc_rel: self.piece_last_det_rel,
                    det_accepted: self.piece_det_acc,
                    det_suppressed: self.piece_det_sup,
                });
            }

            #[inline]
            fn emit_word_with_counts(&mut self, word: &[u8], ctags: &[CountTag], k: Kernels) {
                let word_raw_start = (self.pos as isize - self.delta_exp) as usize;
                let mut w_off = 0usize;
                for ct in ctags {
                    let off = ct.off as usize;
                    debug_assert!(off >= w_off && off < word.len());
                    if off > w_off {
                        self.push_bytes(&word[w_off..off]);
                    }
                    let cur_raw_pos = word_raw_start + off;
                    let cb = word[off];
                    if cur_raw_pos < self.ambig_limit {
                        if cur_raw_pos == 0 {
                            self.starts_at_count = true;
                        }
                        if cur_raw_pos > self.piece_raw_start {
                            self.close_piece(cur_raw_pos, k);
                        }
                        self.piece_buf_off = self.pos;
                        self.piece_raw_start = cur_raw_pos;
                        self.piece_is_ambig = true;
                        self.piece_rep = ct.rep_byte;
                        self.piece_first = cb;
                        self.piece_last_det_rel = u32::MAX;
                        self.piece_det_acc = 0;
                        self.piece_det_sup = 0;
                        self.ambig_limit = cur_raw_pos + 5;
                        self.next_det_elig = cur_raw_pos + 5;
                        self.delta_exp -= 1;
                    } else if cur_raw_pos >= self.next_det_elig {
                        let cnt = cb as usize;
                        self.push_repeat(ct.rep_byte, cnt);
                        self.delta_exp += cnt as isize - 1;
                        self.piece_last_det_rel = (cur_raw_pos - self.piece_raw_start) as u32;
                        self.piece_det_acc += 1;
                        self.next_det_elig = cur_raw_pos + 5;
                    } else {
                        self.push_bytes(&[cb]);
                        self.piece_det_sup += 1;
                    }
                    w_off = off + 1;
                }
                if w_off < word.len() {
                    self.push_bytes(&word[w_off..]);
                }
            }
        }

        let init_lane = |sid: usize,
                         mut b: Vec<u8>,
                         start_node: u32,
                         start_tag: NodeTag,
                         count_tags: &[CountTag],
                         edges: &[u32],
                         extra: &[u32],
                         inline16: &[[u8; INLINE]],
                         lens: &[u8],
                         spelling: &[u8]|
         -> LaneSeg {
            if b.len() < 65_536 {
                b.resize(65_536, 0);
            }
            let e_raw = edges[start_node as usize] & !TAG;
            let (code, nxt) = if wide {
                (extra[start_node as usize] as usize, e_raw)
            } else {
                ((e_raw >> bits) as usize, e_raw & mask)
            };
            let mut lane = LaneSeg {
                active: true,
                sid,
                node: nxt,
                edge: edges[nxt as usize],
                buf: b,
                pos: 0,
                delta_exp: 0,
                ambig_limit: 4,
                next_det_elig: 4,
                starts_at_count: false,
                piece_buf_off: 0,
                piece_raw_start: 0,
                piece_is_ambig: false,
                piece_rep: 0,
                piece_first: 0,
                piece_last_det_rel: u32::MAX,
                piece_det_acc: 0,
                piece_det_sup: 0,
                pieces: Vec::with_capacity(4),
            };
            if start_tag.cnt_len == 0 {
                append_word_seg(&mut lane.buf, &mut lane.pos, code, inline16, lens, spelling);
            } else {
                let word = word_slice(code, inline16, lens, spelling);
                let cs = start_tag.cnt_start as usize;
                let ce = cs + start_tag.cnt_len as usize;
                lane.emit_word_with_counts(word, &count_tags[cs..ce], k);
            }
            lane
        };

        let mut next_sid = 0usize;
        let mut lanes: Vec<LaneSeg> = Vec::with_capacity(4);
        for _ in 0..num_segs.min(4) {
            let sid = next_sid;
            next_sid += 1;
            let buf = std::mem::take(&mut self.frag_bufs[sid]);
            let stag = self.node_tags[self.seg_start_tag_idx[sid]];
            lanes.push(init_lane(
                sid,
                buf,
                self.seg_start_nodes[sid],
                stag,
                &self.count_tags,
                &self.edges,
                &self.extra,
                &self.inline16,
                &self.lens,
                &self.spelling,
            ));
        }

        let mut remaining = num_segs;
        while remaining > 0 {
            for lane in &mut lanes {
                if !lane.active {
                    continue;
                }
                while lane.active && (lane.edge & TAG) != 0 {
                    let tag = *self.lookup_node_tag(lane.node);
                    if tag.seg_id != u16::MAX {
                        let cur_raw_pos = (lane.pos as isize - lane.delta_exp) as usize;
                        lane.close_piece(cur_raw_pos, k);
                        let p_start = self.pieces.len() as u32;
                        self.pieces.extend_from_slice(&lane.pieces);
                        let p_cnt = lane.pieces.len() as u32;
                        let sid = lane.sid;
                        lane.buf.truncate(lane.pos);
                        self.frag_bufs[sid] = std::mem::take(&mut lane.buf);
                        self.segments[sid] = SegmentDesc {
                            next_seg: u32::from(tag.seg_id),
                            buf_idx: sid as u32,
                            piece_start: p_start,
                            piece_count: p_cnt,
                            total_raw_len: cur_raw_pos as u32,
                            starts_at_count: lane.starts_at_count,
                        };
                        remaining -= 1;
                        if next_sid < num_segs {
                            let nsid = next_sid;
                            next_sid += 1;
                            let buf = std::mem::take(&mut self.frag_bufs[nsid]);
                            let stag = self.node_tags[self.seg_start_tag_idx[nsid]];
                            *lane = init_lane(
                                nsid,
                                buf,
                                self.seg_start_nodes[nsid],
                                stag,
                                &self.count_tags,
                                &self.edges,
                                &self.extra,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                        } else {
                            lane.active = false;
                        }
                    } else {
                        let e_clean = lane.edge & !TAG;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e_clean)
                        } else {
                            ((e_clean >> bits) as usize, e_clean & mask)
                        };
                        let word = word_slice(code, &self.inline16, &self.lens, &self.spelling);
                        let cs = tag.cnt_start as usize;
                        let ce = cs + tag.cnt_len as usize;
                        lane.emit_word_with_counts(word, &self.count_tags[cs..ce], k);
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
            if remaining == 0 {
                break;
            }
            if !wide
                && lanes.len() == 4
                && lanes[0].active
                && lanes[1].active
                && lanes[2].active
                && lanes[3].active
            {
                let edges = &self.edges;
                let inline16 = &self.inline16;
                let lens = &self.lens;
                let spelling = &self.spelling;
                let (l01, l23) = lanes.split_at_mut(2);
                let (l0, l1) = l01.split_at_mut(1);
                let (l2, l3) = l23.split_at_mut(1);
                let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);
                let (mut e0, mut e1, mut e2, mut e3) = (l0.edge, l1.edge, l2.edge, l3.edge);
                loop {
                    let (c0, n0) = ((e0 >> bits) as usize, e0 & mask);
                    let (c1, n1) = ((e1 >> bits) as usize, e1 & mask);
                    let (c2, n2) = ((e2 >> bits) as usize, e2 & mask);
                    let (c3, n3) = ((e3 >> bits) as usize, e3 & mask);
                    let (ne0, ne1, ne2, ne3) = (
                        edges[n0 as usize],
                        edges[n1 as usize],
                        edges[n2 as usize],
                        edges[n3 as usize],
                    );
                    append_word_seg(&mut l0.buf, &mut l0.pos, c0, inline16, lens, spelling);
                    append_word_seg(&mut l1.buf, &mut l1.pos, c1, inline16, lens, spelling);
                    append_word_seg(&mut l2.buf, &mut l2.pos, c2, inline16, lens, spelling);
                    append_word_seg(&mut l3.buf, &mut l3.pos, c3, inline16, lens, spelling);
                    e0 = ne0;
                    e1 = ne1;
                    e2 = ne2;
                    e3 = ne3;
                    if ((e0 | e1 | e2 | e3) & TAG) != 0 {
                        l0.node = n0;
                        l0.edge = e0;
                        l1.node = n1;
                        l1.edge = e1;
                        l2.node = n2;
                        l2.edge = e2;
                        l3.node = n3;
                        l3.edge = e3;
                        break;
                    }
                }
            } else {
                for lane in &mut lanes {
                    if !lane.active {
                        continue;
                    }
                    while (lane.edge & TAG) == 0 {
                        let e = lane.edge;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e)
                        } else {
                            ((e >> bits) as usize, e & mask)
                        };
                        append_word_seg(
                            &mut lane.buf,
                            &mut lane.pos,
                            code,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                        );
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
        }
    }

    // ========================================================================
    // Emitter B: `FUSED-CSRF-SLICE-L1` (4 * 4 KiB L1d slabs + L1d-hot CRC)
    // ========================================================================

    fn emit_csrf_l1(&mut self, bits: u32, wide: bool, k: Kernels) {
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        self.segments.resize(num_segs, SegmentDesc::default());
        self.pieces.clear();
        let mask = (1u32 << bits) - 1;

        struct LaneL1 {
            active: bool,
            sid: usize,
            node: u32,
            edge: u32,
            slab: Box<[u8; SLAB]>,
            off: usize,
            buf: Vec<u8>,
            /// Incremental zero-init CRC of the current open piece (`buf[piece_buf_off..]`).
            piece_crc: u32,
            delta_exp: isize,
            ambig_limit: usize,
            next_det_elig: usize,
            starts_at_count: bool,
            piece_buf_off: usize,
            piece_raw_start: usize,
            piece_is_ambig: bool,
            piece_rep: u8,
            piece_first: u8,
            piece_last_det_rel: u32,
            piece_det_acc: u32,
            piece_det_sup: u32,
            pieces: Vec<SegPiece>,
        }

        impl LaneL1 {
            #[inline(always)]
            fn expanded_pos(&self) -> usize {
                self.buf.len() + self.off
            }

            #[cold]
            #[inline(never)]
            fn flush_slab(&mut self, k: Kernels) {
                if self.off == 0 {
                    return;
                }
                let s = &self.slab[..self.off];
                self.piece_crc = crc::update_with(self.piece_crc, s, k);
                self.buf.extend_from_slice(s);
                self.off = 0;
            }

            #[inline(always)]
            fn append_word_fast(
                &mut self,
                code: usize,
                inline16: &[[u8; INLINE]],
                lens: &[u8],
                spelling: &[u8],
                k: Kernels,
            ) {
                let len = lens[code];
                let o = self.off;
                if len != LONG && o <= SLAB - INLINE {
                    self.slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                    self.off = o + usize::from(len);
                } else {
                    self.spill_word(code, len, inline16, spelling, k);
                }
            }

            #[cold]
            #[inline(never)]
            fn spill_word(
                &mut self,
                code: usize,
                len: u8,
                inline16: &[[u8; INLINE]],
                spelling: &[u8],
                k: Kernels,
            ) {
                let word = if len == LONG {
                    long_word(&inline16[code], spelling)
                } else {
                    &inline16[code][..usize::from(len)]
                };
                self.push_bytes(word, k);
            }

            fn push_bytes(&mut self, mut bytes: &[u8], k: Kernels) {
                while !bytes.is_empty() {
                    let take = bytes.len().min(SLAB - self.off);
                    self.slab[self.off..self.off + take].copy_from_slice(&bytes[..take]);
                    self.off += take;
                    bytes = &bytes[take..];
                    if self.off == SLAB {
                        self.flush_slab(k);
                    }
                }
            }

            fn push_repeat(&mut self, byte: u8, mut cnt: usize, k: Kernels) {
                while cnt > 0 {
                    let take = cnt.min(SLAB - self.off);
                    self.slab[self.off..self.off + take].fill(byte);
                    self.off += take;
                    cnt -= take;
                    if self.off == SLAB {
                        self.flush_slab(k);
                    }
                }
            }

            fn close_piece(&mut self, cur_raw_pos: usize, k: Kernels) {
                self.flush_slab(k);
                let body_len = self.buf.len() - self.piece_buf_off;
                self.pieces.push(SegPiece {
                    buf_off: self.piece_buf_off as u32,
                    body_len: body_len as u32,
                    raw_len: (cur_raw_pos - self.piece_raw_start) as u32,
                    body_crc: self.piece_crc,
                    is_ambig_count: self.piece_is_ambig,
                    rep_byte: self.piece_rep,
                    first_byte: self.piece_first,
                    last_det_acc_rel: self.piece_last_det_rel,
                    det_accepted: self.piece_det_acc,
                    det_suppressed: self.piece_det_sup,
                });
                self.piece_crc = 0;
            }

            fn emit_word_with_counts(&mut self, word: &[u8], ctags: &[CountTag], k: Kernels) {
                let word_raw_start = (self.expanded_pos() as isize - self.delta_exp) as usize;
                let mut w_off = 0usize;
                for ct in ctags {
                    let off = ct.off as usize;
                    if off > w_off {
                        self.push_bytes(&word[w_off..off], k);
                    }
                    let cur_raw_pos = word_raw_start + off;
                    let cb = word[off];
                    if cur_raw_pos < self.ambig_limit {
                        if cur_raw_pos == 0 {
                            self.starts_at_count = true;
                        }
                        if cur_raw_pos > self.piece_raw_start {
                            self.close_piece(cur_raw_pos, k);
                        }
                        self.piece_buf_off = self.buf.len();
                        self.piece_crc = 0;
                        self.piece_raw_start = cur_raw_pos;
                        self.piece_is_ambig = true;
                        self.piece_rep = ct.rep_byte;
                        self.piece_first = cb;
                        self.piece_last_det_rel = u32::MAX;
                        self.piece_det_acc = 0;
                        self.piece_det_sup = 0;
                        self.ambig_limit = cur_raw_pos + 5;
                        self.next_det_elig = cur_raw_pos + 5;
                        self.delta_exp -= 1;
                    } else if cur_raw_pos >= self.next_det_elig {
                        let cnt = cb as usize;
                        self.push_repeat(ct.rep_byte, cnt, k);
                        self.delta_exp += cnt as isize - 1;
                        self.piece_last_det_rel = (cur_raw_pos - self.piece_raw_start) as u32;
                        self.piece_det_acc += 1;
                        self.next_det_elig = cur_raw_pos + 5;
                    } else {
                        self.push_bytes(&[cb], k);
                        self.piece_det_sup += 1;
                    }
                    w_off = off + 1;
                }
                if w_off < word.len() {
                    self.push_bytes(&word[w_off..], k);
                }
            }
        }

        let init_lane = |sid: usize,
                         slab: Box<[u8; SLAB]>,
                         mut buf: Vec<u8>,
                         start_node: u32,
                         start_tag: NodeTag,
                         count_tags: &[CountTag],
                         edges: &[u32],
                         extra: &[u32],
                         inline16: &[[u8; INLINE]],
                         lens: &[u8],
                         spelling: &[u8]|
         -> LaneL1 {
            buf.clear();
            if buf.capacity() < 65_536 {
                buf.reserve(65_536 - buf.capacity());
            }
            let e_raw = edges[start_node as usize] & !TAG;
            let (code, nxt) = if wide {
                (extra[start_node as usize] as usize, e_raw)
            } else {
                ((e_raw >> bits) as usize, e_raw & mask)
            };
            let mut lane = LaneL1 {
                active: true,
                sid,
                node: nxt,
                edge: edges[nxt as usize],
                slab,
                off: 0,
                buf,
                piece_crc: 0,
                delta_exp: 0,
                ambig_limit: 4,
                next_det_elig: 4,
                starts_at_count: false,
                piece_buf_off: 0,
                piece_raw_start: 0,
                piece_is_ambig: false,
                piece_rep: 0,
                piece_first: 0,
                piece_last_det_rel: u32::MAX,
                piece_det_acc: 0,
                piece_det_sup: 0,
                pieces: Vec::with_capacity(4),
            };
            if start_tag.cnt_len == 0 {
                lane.append_word_fast(code, inline16, lens, spelling, k);
            } else {
                let word = word_slice(code, inline16, lens, spelling);
                let cs = start_tag.cnt_start as usize;
                let ce = cs + start_tag.cnt_len as usize;
                lane.emit_word_with_counts(word, &count_tags[cs..ce], k);
            }
            lane
        };

        let mut next_sid = 0usize;
        let mut lanes: Vec<LaneL1> = Vec::with_capacity(4);
        for _ in 0..num_segs.min(4) {
            let sid = next_sid;
            next_sid += 1;
            let slab = self.take_csrf_slab();
            let buf = std::mem::take(&mut self.frag_bufs[sid]);
            let stag = self.node_tags[self.seg_start_tag_idx[sid]];
            lanes.push(init_lane(
                sid,
                slab,
                buf,
                self.seg_start_nodes[sid],
                stag,
                &self.count_tags,
                &self.edges,
                &self.extra,
                &self.inline16,
                &self.lens,
                &self.spelling,
            ));
        }

        let mut remaining = num_segs;
        while remaining > 0 {
            for lane in &mut lanes {
                if !lane.active {
                    continue;
                }
                while lane.active && (lane.edge & TAG) != 0 {
                    let tag = *self.lookup_node_tag(lane.node);
                    if tag.seg_id != u16::MAX {
                        let cur_raw_pos = (lane.expanded_pos() as isize - lane.delta_exp) as usize;
                        lane.close_piece(cur_raw_pos, k);
                        let p_start = self.pieces.len() as u32;
                        self.pieces.extend_from_slice(&lane.pieces);
                        let p_cnt = lane.pieces.len() as u32;
                        let sid = lane.sid;
                        self.frag_bufs[sid] = std::mem::take(&mut lane.buf);
                        self.segments[sid] = SegmentDesc {
                            next_seg: u32::from(tag.seg_id),
                            buf_idx: sid as u32,
                            piece_start: p_start,
                            piece_count: p_cnt,
                            total_raw_len: cur_raw_pos as u32,
                            starts_at_count: lane.starts_at_count,
                        };
                        remaining -= 1;
                        if next_sid < num_segs {
                            let nsid = next_sid;
                            next_sid += 1;
                            let mut buf = std::mem::take(&mut self.frag_bufs[nsid]);
                            buf.clear();
                            if buf.capacity() < 65_536 {
                                buf.reserve(65_536 - buf.capacity());
                            }
                            let start_node = self.seg_start_nodes[nsid];
                            let stag = self.node_tags[self.seg_start_tag_idx[nsid]];
                            let e_raw = self.edges[start_node as usize] & !TAG;
                            let (code, nxt) = if wide {
                                (self.extra[start_node as usize] as usize, e_raw)
                            } else {
                                ((e_raw >> bits) as usize, e_raw & mask)
                            };
                            lane.sid = nsid;
                            lane.node = nxt;
                            lane.edge = self.edges[nxt as usize];
                            lane.off = 0;
                            lane.buf = buf;
                            lane.piece_crc = 0;
                            lane.delta_exp = 0;
                            lane.ambig_limit = 4;
                            lane.next_det_elig = 4;
                            lane.starts_at_count = false;
                            lane.piece_buf_off = 0;
                            lane.piece_raw_start = 0;
                            lane.piece_is_ambig = false;
                            lane.piece_rep = 0;
                            lane.piece_first = 0;
                            lane.piece_last_det_rel = u32::MAX;
                            lane.piece_det_acc = 0;
                            lane.piece_det_sup = 0;
                            lane.pieces.clear();
                            if stag.cnt_len == 0 {
                                lane.append_word_fast(
                                    code,
                                    &self.inline16,
                                    &self.lens,
                                    &self.spelling,
                                    k,
                                );
                            } else {
                                let word =
                                    word_slice(code, &self.inline16, &self.lens, &self.spelling);
                                let cs = stag.cnt_start as usize;
                                let ce = cs + stag.cnt_len as usize;
                                lane.emit_word_with_counts(word, &self.count_tags[cs..ce], k);
                            }
                        } else {
                            lane.active = false;
                        }
                    } else {
                        let e_clean = lane.edge & !TAG;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e_clean)
                        } else {
                            ((e_clean >> bits) as usize, e_clean & mask)
                        };
                        let word = word_slice(code, &self.inline16, &self.lens, &self.spelling);
                        let cs = tag.cnt_start as usize;
                        let ce = cs + tag.cnt_len as usize;
                        lane.emit_word_with_counts(word, &self.count_tags[cs..ce], k);
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
            if remaining == 0 {
                break;
            }
            #[inline(never)]
            #[allow(clippy::too_many_arguments)]
            fn run_4_l1(
                lanes: &mut [LaneL1],
                edges: &[u32],
                inline16: &[[u8; INLINE]],
                lens: &[u8],
                spelling: &[u8],
                bits: u32,
                mask: u32,
                k: Kernels,
            ) {
                let nw = lens.len().min(inline16.len());
                let lens = &lens[..nw];
                let inline16 = &inline16[..nw];
                let mut j: [u32; 4] = [lanes[0].node, lanes[1].node, lanes[2].node, lanes[3].node];
                let mut off: [usize; 4] = [lanes[0].off, lanes[1].off, lanes[2].off, lanes[3].off];
                loop {
                    let e: [u32; 4] = [
                        edges[j[0] as usize],
                        edges[j[1] as usize],
                        edges[j[2] as usize],
                        edges[j[3] as usize],
                    ];
                    if ((e[0] | e[1] | e[2] | e[3]) as i32) < 0 {
                        for i in 0..4 {
                            lanes[i].node = j[i];
                            lanes[i].edge = e[i];
                            lanes[i].off = off[i];
                        }
                        break;
                    }
                    for i in 0..4 {
                        let code = (e[i] >> bits) as usize;
                        j[i] = e[i] & mask;
                        let len = lens[code];
                        let o = off[i];
                        if len != LONG && o <= SLAB - INLINE {
                            lanes[i].slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                            off[i] = o + usize::from(len);
                        } else if len == LONG {
                            let word = long_word(&inline16[code], spelling);
                            let wlen = word.len();
                            if wlen <= SLAB - o {
                                lanes[i].slab[o..o + wlen].copy_from_slice(word);
                                off[i] = o + wlen;
                            } else {
                                lanes[i].off = o;
                                lanes[i].push_bytes(word, k);
                                off[i] = lanes[i].off;
                            }
                        } else {
                            lanes[i].off = o;
                            lanes[i].spill_word(code, len, inline16, spelling, k);
                            off[i] = lanes[i].off;
                        }
                    }
                }
            }

            if !wide
                && lanes.len() == 4
                && lanes[0].active
                && lanes[1].active
                && lanes[2].active
                && lanes[3].active
            {
                run_4_l1(
                    &mut lanes,
                    &self.edges,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    bits,
                    mask,
                    k,
                );
            } else {
                for lane in &mut lanes {
                    if !lane.active {
                        continue;
                    }
                    while (lane.edge & TAG) == 0 {
                        let e = lane.edge;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e)
                        } else {
                            ((e >> bits) as usize, e & mask)
                        };
                        lane.append_word_fast(code, &self.inline16, &self.lens, &self.spelling, k);
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
        }
        for lane in lanes {
            self.return_csrf_slab(lane.slab);
        }
    }

    // ========================================================================
    // Matched Dense Control (`FUSED-DENSE-CTRL`, port of shipped `lanes.rs`)
    // ========================================================================

    pub fn decode_open_dense_ctrl(
        &mut self,
        records: &[u16],
        n: u32,
        orig_ptr: u32,
        pre_out: &mut Vec<u8>,
        stats: &mut FusedStats,
        time_stages: bool,
    ) -> bool {
        let Some((m_cap, strips_cap)) = open_cap(records.len(), n as usize, orig_ptr) else {
            return false;
        };
        let Some((m, mark, bits, wide)) = self.build_open_graph::<false>(
            records,
            None,
            n,
            orig_ptr,
            m_cap,
            strips_cap,
            stats,
            time_stages,
        ) else {
            return false;
        };
        let t_em = if time_stages {
            Some(std::time::Instant::now())
        } else {
            None
        };
        self.emit_dense_lanes(m, mark, bits, wide, n as usize, pre_out);
        if let Some(t) = t_em {
            stats.emit_ns += t.elapsed().as_nanos() as u64;
        }
        true
    }

    fn emit_dense_lanes(
        &mut self,
        m: u32,
        mark: u32,
        bits: u32,
        wide: bool,
        n: usize,
        out: &mut Vec<u8>,
    ) {
        let mask = (1u32 << bits) - 1;
        out.clear();
        if out.capacity() < n + INLINE {
            out.reserve(n + INLINE - out.capacity());
        }
        if wide || m < 256 {
            let mut node = mark;
            while out.len() < n {
                let e = self.edges[node as usize];
                let (code, nxt) = if wide {
                    (self.extra[node as usize] as usize, e)
                } else {
                    ((e >> bits) as usize, e & mask)
                };
                let w = word_slice(code, &self.inline16, &self.lens, &self.spelling);
                out.extend_from_slice(w);
                node = nxt;
            }
            return;
        }

        let mut anchors = [0u32; STRIDE_ANCHORS];
        for (k_a, slot) in anchors.iter_mut().enumerate() {
            let a =
                ((mark as u64 + (k_a as u64 * m as u64) / STRIDE_ANCHORS as u64) % m as u64) as u32;
            *slot = a;
            self.edges[a as usize] |= TAG;
        }

        self.dense_chunk_seg.clear();
        self.dense_tails.clear();
        self.dense_order.clear();
        self.dense_visited.clear();

        let mut ends = [0u32; STRIDE_ANCHORS];
        let mut tail_span = [(0u32, 0u16); STRIDE_ANCHORS];

        struct DLane {
            slab: Box<[u8; SLAB]>,
            j: u32,
            off: u16,
            seg: u8,
            active: bool,
        }

        let mut lanes: Vec<DLane> = (0..4)
            .map(|_| DLane {
                slab: self.take_dense_slab(),
                j: 0,
                off: 0,
                seg: 0,
                active: false,
            })
            .collect();

        let flush_chunk = |lane: &mut DLane, out: &mut Vec<u8>, chunk_seg: &mut Vec<u8>| {
            out.extend_from_slice(&*lane.slab);
            chunk_seg.push(lane.seg);
            lane.off = 0;
        };

        let append_dlane = |lane: &mut DLane,
                            edge: u32,
                            inline16: &[[u8; INLINE]],
                            lens: &[u8],
                            spelling: &[u8],
                            out: &mut Vec<u8>,
                            chunk_seg: &mut Vec<u8>| {
            let code = (edge >> bits) as usize;
            lane.j = edge & mask;
            let len = lens[code];
            let o = usize::from(lane.off);
            if len != LONG && o <= SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                lane.off = (o + usize::from(len)) as u16;
            } else {
                let mut w = word_slice(code, inline16, lens, spelling);
                while !w.is_empty() {
                    let o = usize::from(lane.off);
                    let take = w.len().min(SLAB - o);
                    lane.slab[o..o + take].copy_from_slice(&w[..take]);
                    lane.off = (o + take) as u16;
                    w = &w[take..];
                    if usize::from(lane.off) == SLAB {
                        flush_chunk(lane, out, chunk_seg);
                    }
                }
            }
        };

        let mut next_seg = 0usize;
        let mut remaining = STRIDE_ANCHORS;
        for lane in &mut lanes {
            if next_seg < STRIDE_ANCHORS {
                lane.seg = next_seg as u8;
                lane.off = 0;
                lane.active = true;
                next_seg += 1;
                let e0 = self.edges[anchors[usize::from(lane.seg)] as usize] & !TAG;
                append_dlane(
                    lane,
                    e0,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    out,
                    &mut self.dense_chunk_seg,
                );
            }
        }

        while remaining > 0 {
            for lane in &mut lanes {
                if !lane.active {
                    continue;
                }
                while lane.active && (self.edges[lane.j as usize] & TAG) != 0 {
                    let seg = usize::from(lane.seg);
                    ends[seg] = lane.j;
                    let off = usize::from(lane.off);
                    if off == SLAB {
                        flush_chunk(lane, out, &mut self.dense_chunk_seg);
                    } else if off > 0 {
                        let start = self.dense_tails.len() as u32;
                        self.dense_tails.extend_from_slice(&lane.slab[..off]);
                        tail_span[seg] = (start, off as u16);
                        lane.off = 0;
                    }
                    remaining -= 1;
                    if next_seg < STRIDE_ANCHORS {
                        lane.seg = next_seg as u8;
                        lane.off = 0;
                        next_seg += 1;
                        let e0 = self.edges[anchors[usize::from(lane.seg)] as usize] & !TAG;
                        append_dlane(
                            lane,
                            e0,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                            out,
                            &mut self.dense_chunk_seg,
                        );
                    } else {
                        lane.active = false;
                    }
                }
            }
            if remaining == 0 {
                break;
            }
            #[cold]
            #[inline(never)]
            fn spill_dlane(
                lane: &mut DLane,
                mut w: &[u8],
                out: &mut Vec<u8>,
                chunk_seg: &mut Vec<u8>,
            ) {
                while !w.is_empty() {
                    let o = usize::from(lane.off);
                    let take = w.len().min(SLAB - o);
                    lane.slab[o..o + take].copy_from_slice(&w[..take]);
                    lane.off = (o + take) as u16;
                    w = &w[take..];
                    if usize::from(lane.off) == SLAB {
                        out.extend_from_slice(&*lane.slab);
                        chunk_seg.push(lane.seg);
                        lane.off = 0;
                    }
                }
            }

            #[inline(never)]
            #[allow(clippy::too_many_arguments)]
            fn run_4_dense(
                lanes: &mut [DLane],
                edges: &[u32],
                inline16: &[[u8; INLINE]],
                lens: &[u8],
                spelling: &[u8],
                bits: u32,
                mask: u32,
                out: &mut Vec<u8>,
                chunk_seg: &mut Vec<u8>,
            ) {
                let nw = lens.len().min(inline16.len());
                let lens = &lens[..nw];
                let inline16 = &inline16[..nw];
                let mut j: [u32; 4] = [lanes[0].j, lanes[1].j, lanes[2].j, lanes[3].j];
                let mut off: [usize; 4] = [
                    usize::from(lanes[0].off),
                    usize::from(lanes[1].off),
                    usize::from(lanes[2].off),
                    usize::from(lanes[3].off),
                ];
                loop {
                    let e: [u32; 4] = [
                        edges[j[0] as usize],
                        edges[j[1] as usize],
                        edges[j[2] as usize],
                        edges[j[3] as usize],
                    ];
                    if ((e[0] | e[1] | e[2] | e[3]) as i32) < 0 {
                        for i in 0..4 {
                            lanes[i].j = j[i];
                            lanes[i].off = off[i] as u16;
                        }
                        break;
                    }
                    for i in 0..4 {
                        let code = (e[i] >> bits) as usize;
                        j[i] = e[i] & mask;
                        let len = lens[code];
                        let o = off[i];
                        if len != LONG && o <= SLAB - INLINE {
                            lanes[i].slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                            off[i] = o + usize::from(len);
                        } else if len == LONG {
                            let word = long_word(&inline16[code], spelling);
                            let wlen = word.len();
                            if wlen <= SLAB - o {
                                lanes[i].slab[o..o + wlen].copy_from_slice(word);
                                off[i] = o + wlen;
                            } else {
                                lanes[i].off = o as u16;
                                spill_dlane(&mut lanes[i], word, out, chunk_seg);
                                off[i] = usize::from(lanes[i].off);
                            }
                        } else {
                            lanes[i].off = o as u16;
                            let word = &inline16[code][..usize::from(len)];
                            spill_dlane(&mut lanes[i], word, out, chunk_seg);
                            off[i] = usize::from(lanes[i].off);
                        }
                    }
                }
            }

            if lanes[0].active && lanes[1].active && lanes[2].active && lanes[3].active {
                run_4_dense(
                    &mut lanes,
                    &self.edges,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    bits,
                    mask,
                    out,
                    &mut self.dense_chunk_seg,
                );
            } else {
                for lane in &mut lanes {
                    if !lane.active {
                        continue;
                    }
                    loop {
                        let e = self.edges[lane.j as usize];
                        if (e & TAG) != 0 {
                            break;
                        }
                        append_dlane(
                            lane,
                            e,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                            out,
                            &mut self.dense_chunk_seg,
                        );
                    }
                }
            }
        }

        // Order segments into cycle order, permute 4 KiB chunks in-place, shift tails (exact `lanes.rs`).
        let mut seg_order = [0usize; STRIDE_ANCHORS];
        let mut cur_s = 0usize;
        for slot in &mut seg_order {
            *slot = cur_s;
            let end_node = ends[cur_s];
            cur_s = anchors.iter().position(|&a| a == end_node).unwrap();
        }
        let mut seg_rank = [0usize; STRIDE_ANCHORS];
        let mut seg_chunks = [0usize; STRIDE_ANCHORS];
        for (rank, &s) in seg_order.iter().enumerate() {
            seg_rank[s] = rank;
        }
        for &s in &self.dense_chunk_seg {
            seg_chunks[usize::from(s)] += 1;
        }
        let mut seg_chunk_start = [0usize; STRIDE_ANCHORS];
        let mut csum = 0usize;
        for (rank, &s) in seg_order.iter().enumerate() {
            seg_chunk_start[rank] = csum;
            csum += seg_chunks[s];
        }
        let n_chunks = self.dense_chunk_seg.len();
        self.dense_order.resize(n_chunks, 0);
        let mut cursor = seg_chunk_start;
        for (ci, &s) in self.dense_chunk_seg.iter().enumerate() {
            let r = seg_rank[usize::from(s)];
            self.dense_order[cursor[r]] = ci as u16;
            cursor[r] += 1;
        }
        // In-place cycle permutation using lanes[0].slab as scratch
        self.dense_visited.resize(n_chunks, false);
        self.dense_visited.fill(false);
        let tmp = &mut *lanes[0].slab;
        for start_c in 0..n_chunks {
            if self.dense_visited[start_c] || usize::from(self.dense_order[start_c]) == start_c {
                self.dense_visited[start_c] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start_c * SLAB..(start_c + 1) * SLAB]);
            let mut dst_c = start_c;
            loop {
                self.dense_visited[dst_c] = true;
                let src_c = usize::from(self.dense_order[dst_c]);
                if src_c == start_c {
                    out[dst_c * SLAB..(dst_c + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                let (s_lo, d_lo) = (src_c * SLAB, dst_c * SLAB);
                out.copy_within(s_lo..s_lo + SLAB, d_lo);
                dst_c = src_c;
            }
        }
        // Backward shift + tail insertion
        out.resize(n, 0);
        let mut dst_end = n;
        for rank in (0..STRIDE_ANCHORS).rev() {
            let s = seg_order[rank];
            let (t_off, t_len) = tail_span[s];
            let tl = usize::from(t_len);
            if tl > 0 {
                dst_end -= tl;
                let to = t_off as usize;
                out[dst_end..dst_end + tl].copy_from_slice(&self.dense_tails[to..to + tl]);
            }
            let c_cnt = seg_chunks[s];
            if c_cnt > 0 {
                let bytes = c_cnt * SLAB;
                let src_start = seg_chunk_start[rank] * SLAB;
                dst_end -= bytes;
                if src_start != dst_end {
                    out.copy_within(src_start..src_start + bytes, dst_end);
                }
            }
        }
        debug_assert_eq!(dst_end, 0);
        for lane in lanes {
            self.return_dense_slab(lane.slab);
        }
        let _ = MAX_TAILS;
    }

    // ========================================================================
    // Full Decode Entry Points (Open + Non-Open Fallback)
    // ========================================================================

    #[allow(clippy::too_many_arguments)]
    pub fn decode_from_runs(
        &mut self,
        records: &[u16],
        counts_opt: Option<&[u32; 256]>,
        n: u32,
        orig_ptr: u32,
        expected_crc: u32,
        k: Kernels,
        emit_mode: EmitMode,
        force_open: bool,
        stats: &mut FusedStats,
        time_stages: bool,
    ) -> Result<usize, CsrfError> {
        if n == 0 {
            self.ops.clear();
            return Ok(0);
        }
        let cap = if force_open && n <= 900_000 && orig_ptr < n {
            Some((u32::MAX, usize::MAX))
        } else {
            open_cap(records.len(), n as usize, orig_ptr)
        };
        if let Some((m_cap, strips_cap)) = cap {
            if let Some((m, mark, bits, wide)) = self.build_open_graph::<true>(
                records,
                counts_opt,
                n,
                orig_ptr,
                m_cap,
                strips_cap,
                stats,
                time_stages,
            ) {
                let t_em = if time_stages {
                    Some(std::time::Instant::now())
                } else {
                    None
                };
                self.setup_csrf_tags(m, mark, stats);
                match emit_mode {
                    EmitMode::CsrfSeg => self.emit_csrf_seg(bits, wide, k),
                    EmitMode::CsrfL1Slab => self.emit_csrf_l1(bits, wide, k),
                }
                if let Some(t) = t_em {
                    stats.emit_ns += t.elapsed().as_nanos() as u64;
                }
                let t_set = if time_stages {
                    Some(std::time::Instant::now())
                } else {
                    None
                };
                let (exp_len, acc, sup, amb) = self.settle_and_verify(n as usize, expected_crc)?;
                if let Some(t) = t_set {
                    stats.settle_ns += t.elapsed().as_nanos() as u64;
                }
                stats.num_segments += self.seg_start_nodes.len();
                stats.num_pieces += self.pieces.len();
                stats.accepted_counts += acc;
                stats.suppressed_counts += sup;
                stats.ambig_seam_counts += amb;
                return Ok(exp_len);
            }
        }

        // Non-Open fallback (tiny/dense blocks) via exact forward Psi CSRF
        let mut counts = [0u32; 256];
        match counts_opt {
            Some(c) => counts = *c,
            None => {
                for &rec in records {
                    counts[(rec >> 8) as usize] += u32::from(rec & 0xFF);
                }
            }
        }
        let mut cands = Vec::new();
        let mut finder = crate::counts::CountFinder::new();
        finder.find_from_records_with_counts(records, &counts, &mut cands);
        self.decode_non_open_runs(
            records,
            &counts,
            n,
            orig_ptr,
            expected_crc,
            &cands,
            k,
            stats,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_from_column(
        &mut self,
        l: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        expected_crc: u32,
        k: Kernels,
        stats: &mut FusedStats,
    ) -> Result<usize, CsrfError> {
        let n = l.len() as u32;
        if n == 0 {
            self.ops.clear();
            return Ok(0);
        }
        let mut cands = Vec::new();
        let mut finder = crate::counts::CountFinder::new();
        finder.find_from_column(l, counts, &mut cands);
        let mut write = starts(*counts);
        self.psi.resize(n as usize, 0);
        for (pos, &b) in l.iter().enumerate() {
            let a = b as usize;
            let dst = write[a] as usize;
            self.psi[dst] = ((pos as u32) << 8) | u32::from(b);
            write[a] += 1;
        }
        self.run_psi_csrf(n, orig_ptr, expected_crc, &cands, k, stats)
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_non_open_runs(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        orig_ptr: u32,
        expected_crc: u32,
        cands: &[CountCandidate],
        k: Kernels,
        stats: &mut FusedStats,
    ) -> Result<usize, CsrfError> {
        let mut write = starts(*counts);
        self.psi.resize(n as usize, 0);
        let mut pos = 0u32;
        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            let dst = write[a] as usize;
            let mut val = (pos << 8) | (a as u32);
            for slot in &mut self.psi[dst..dst + w as usize] {
                *slot = val;
                val += 256;
            }
            write[a] += w;
            pos += w;
        }
        self.run_psi_csrf(n, orig_ptr, expected_crc, cands, k, stats)
    }

    fn run_psi_csrf(
        &mut self,
        n: u32,
        orig_ptr: u32,
        expected_crc: u32,
        cands: &[CountCandidate],
        k: Kernels,
        stats: &mut FusedStats,
    ) -> Result<usize, CsrfError> {
        self.count_tags.clear();
        for &c in cands {
            self.count_tags.push(CountTag {
                node: c.row,
                off: 0,
                rep_byte: c.rep_byte,
            });
        }
        self.node_tags.clear();
        let mut mark_present = false;
        for (i, ct) in self.count_tags.iter().enumerate() {
            let seg_id = if ct.node == orig_ptr {
                mark_present = true;
                0u16
            } else {
                u16::MAX
            };
            self.node_tags.push(NodeTag {
                node: ct.node,
                seg_id,
                cnt_start: i as u32,
                cnt_len: 1,
            });
        }
        if !mark_present {
            self.node_tags.push(NodeTag {
                node: orig_ptr,
                seg_id: 0,
                cnt_start: 0,
                cnt_len: 0,
            });
            self.node_tags.sort_unstable_by_key(|t| t.node);
        }
        self.seg_start_nodes.clear();
        self.seg_start_nodes.push(orig_ptr);
        if n >= 32_768 {
            for k_a in 1..STRIDE_ANCHORS {
                let mut cand = ((orig_ptr as u64 + (k_a as u64 * n as u64) / STRIDE_ANCHORS as u64)
                    % n as u64) as u32;
                let mut found = false;
                for _ in 0..8 {
                    if self
                        .node_tags
                        .binary_search_by_key(&cand, |t| t.node)
                        .is_err()
                    {
                        found = true;
                        break;
                    }
                    cand = (cand + 1) % n;
                }
                if found {
                    let sid = self.seg_start_nodes.len() as u16;
                    self.seg_start_nodes.push(cand);
                    self.node_tags.push(NodeTag {
                        node: cand,
                        seg_id: sid,
                        cnt_start: 0,
                        cnt_len: 0,
                    });
                    self.node_tags.sort_unstable_by_key(|t| t.node);
                }
            }
        }
        for t in &self.node_tags {
            self.psi[t.node as usize] |= TAG;
        }
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        self.segments.resize(num_segs, SegmentDesc::default());
        self.pieces.clear();
        for sid in 0..num_segs {
            let mut buf = std::mem::take(&mut self.frag_bufs[sid]);
            buf.clear();
            let start_row = self.seg_start_nodes[sid];
            let stag = *self.lookup_node_tag(start_row);
            let starts_at_count = stag.cnt_len > 0;
            let start_rep = if starts_at_count {
                self.count_tags[stag.cnt_start as usize].rep_byte
            } else {
                0
            };
            let e0 = self.psi[start_row as usize] & !TAG;
            let b0 = (e0 & 0xFF) as u8;
            let mut row = e0 >> 8;
            let mut piece_buf_off = 0usize;
            let mut piece_raw_start = 0usize;
            let mut piece_is_ambig = starts_at_count;
            let mut piece_rep = start_rep;
            let mut piece_first = if starts_at_count { b0 } else { 0 };
            let mut piece_last_det_rel = u32::MAX;
            let mut piece_det_acc = 0u32;
            let mut piece_det_sup = 0u32;
            let mut ambig_limit = if starts_at_count { 5usize } else { 4usize };
            let mut next_det_elig = 4usize;
            if !starts_at_count {
                buf.push(b0);
            }
            let mut raw_pos = 1usize;
            let p_start = self.pieces.len() as u32;
            let next_seg = loop {
                let e_raw = self.psi[row as usize];
                if (e_raw & TAG) == 0 {
                    buf.push((e_raw & 0xFF) as u8);
                    row = e_raw >> 8;
                    raw_pos += 1;
                    continue;
                }
                let tag = *self.lookup_node_tag(row);
                if tag.seg_id != u16::MAX {
                    break u32::from(tag.seg_id);
                }
                let e = e_raw & !TAG;
                let byte = (e & 0xFF) as u8;
                let nxt = e >> 8;
                let rep = self.count_tags[tag.cnt_start as usize].rep_byte;
                if raw_pos < ambig_limit {
                    let body = &buf[piece_buf_off..];
                    self.pieces.push(SegPiece {
                        buf_off: piece_buf_off as u32,
                        body_len: body.len() as u32,
                        raw_len: (raw_pos - piece_raw_start) as u32,
                        body_crc: zero_crc(body, k),
                        is_ambig_count: piece_is_ambig,
                        rep_byte: piece_rep,
                        first_byte: piece_first,
                        last_det_acc_rel: piece_last_det_rel,
                        det_accepted: piece_det_acc,
                        det_suppressed: piece_det_sup,
                    });
                    piece_buf_off = buf.len();
                    piece_raw_start = raw_pos;
                    piece_is_ambig = true;
                    piece_rep = rep;
                    piece_first = byte;
                    piece_last_det_rel = u32::MAX;
                    piece_det_acc = 0;
                    piece_det_sup = 0;
                    ambig_limit = raw_pos + 5;
                    next_det_elig = raw_pos + 5;
                } else if raw_pos >= next_det_elig {
                    let cnt = byte as usize;
                    if cnt > 0 {
                        let old = buf.len();
                        buf.resize(old + cnt, rep);
                    }
                    piece_last_det_rel = (raw_pos - piece_raw_start) as u32;
                    piece_det_acc += 1;
                    next_det_elig = raw_pos + 5;
                } else {
                    buf.push(byte);
                    piece_det_sup += 1;
                }
                row = nxt;
                raw_pos += 1;
            };
            let body = &buf[piece_buf_off..];
            self.pieces.push(SegPiece {
                buf_off: piece_buf_off as u32,
                body_len: body.len() as u32,
                raw_len: (raw_pos - piece_raw_start) as u32,
                body_crc: zero_crc(body, k),
                is_ambig_count: piece_is_ambig,
                rep_byte: piece_rep,
                first_byte: piece_first,
                last_det_acc_rel: piece_last_det_rel,
                det_accepted: piece_det_acc,
                det_suppressed: piece_det_sup,
            });
            let p_cnt = self.pieces.len() as u32 - p_start;
            self.frag_bufs[sid] = buf;
            self.segments[sid] = SegmentDesc {
                next_seg,
                buf_idx: sid as u32,
                piece_start: p_start,
                piece_count: p_cnt,
                total_raw_len: raw_pos as u32,
                starts_at_count,
            };
        }
        let (exp_len, acc, sup, amb) = self.settle_and_verify(n as usize, expected_crc)?;
        stats.num_segments += num_segs;
        stats.num_pieces += self.pieces.len();
        stats.accepted_counts += acc;
        stats.suppressed_counts += sup;
        stats.ambig_seam_counts += amb;
        Ok(exp_len)
    }

    pub fn settle_and_verify(
        &mut self,
        n: usize,
        expected_crc: u32,
    ) -> Result<(usize, usize, usize, usize), CsrfError> {
        self.ops.clear();
        let mut cur_seg = 0u32;
        let mut raw_pos = 0usize;
        let mut next_eligible = 4usize;
        let mut expanded_len = 0usize;
        let mut crc_state = !0u32;
        let mut accepted = 0usize;
        let mut suppressed = 0usize;
        let mut ambig = 0usize;

        while raw_pos < n {
            let seg = self.segments[cur_seg as usize];
            if seg.total_raw_len == 0 {
                return Err(CsrfError::InvalidCycle);
            }
            let ps = seg.piece_start as usize;
            let pe = ps + seg.piece_count as usize;
            for pi in ps..pe {
                let p = self.pieces[pi];
                if p.is_ambig_count {
                    ambig += 1;
                    if raw_pos >= next_eligible {
                        accepted += 1;
                        let cnt = p.first_byte;
                        if cnt > 0 {
                            self.ops.push(DeliveryOp::Fill {
                                byte: p.rep_byte,
                                count: cnt,
                            });
                            crc_state = extend_repeat(crc_state, p.rep_byte, cnt as usize);
                            expanded_len += cnt as usize;
                        }
                        next_eligible = raw_pos + 5;
                    } else {
                        suppressed += 1;
                        self.ops.push(DeliveryOp::Byte(p.first_byte));
                        crc_state = extend_byte(crc_state, p.first_byte);
                        expanded_len += 1;
                    }
                }
                if p.body_len > 0 {
                    self.ops.push(DeliveryOp::Slice {
                        buf_idx: seg.buf_idx,
                        off: p.buf_off,
                        len: p.body_len,
                    });
                    crc_state = combine_state(crc_state, p.body_crc, p.body_len as usize);
                    expanded_len += p.body_len as usize;
                }
                accepted += p.det_accepted as usize;
                suppressed += p.det_suppressed as usize;
                if p.last_det_acc_rel != u32::MAX {
                    next_eligible = raw_pos + p.last_det_acc_rel as usize + 5;
                }
                raw_pos += p.raw_len as usize;
            }
            cur_seg = seg.next_seg;
        }
        if cur_seg != 0 || raw_pos != n {
            return Err(CsrfError::InvalidCycle);
        }
        if self.segments[0].starts_at_count && n >= next_eligible {
            return Err(CsrfError::TruncatedRle1);
        }
        let got_crc = !crc_state;
        if got_crc != expected_crc {
            return Err(CsrfError::CrcMismatch {
                expected: expected_crc,
                got: got_crc,
            });
        }
        Ok((expanded_len, accepted, suppressed, ambig))
    }

    #[inline]
    pub fn deliver_slice_fold(&self, init_acc: u64) -> u64 {
        let mut cf = CarryFold::new(init_acc);
        for &op in &self.ops {
            match op {
                DeliveryOp::Slice { buf_idx, off, len } => {
                    let b = &self.frag_bufs[buf_idx as usize];
                    let s = off as usize;
                    cf.push_slice(&b[s..s + len as usize]);
                }
                DeliveryOp::Byte(byte) => cf.push_slice(&[byte]),
                DeliveryOp::Fill { byte, count } => cf.push_repeat(byte, count as usize),
            }
        }
        cf.finish_block()
    }

    pub fn scatter_contiguous(&mut self, expanded_len: usize) {
        self.contig_out.resize(expanded_len, 0);
        let mut dst = 0usize;
        for &op in &self.ops {
            match op {
                DeliveryOp::Slice { buf_idx, off, len } => {
                    let s = off as usize;
                    let l = len as usize;
                    self.contig_out[dst..dst + l]
                        .copy_from_slice(&self.frag_bufs[buf_idx as usize][s..s + l]);
                    dst += l;
                }
                DeliveryOp::Byte(byte) => {
                    self.contig_out[dst] = byte;
                    dst += 1;
                }
                DeliveryOp::Fill { byte, count } => {
                    let c = count as usize;
                    self.contig_out[dst..dst + c].fill(byte);
                    dst += c;
                }
            }
        }
        debug_assert_eq!(dst, expanded_len);
    }

    #[inline]
    pub fn deliver_contig_fold(&self, init_acc: u64) -> u64 {
        fold_contiguous(init_acc, &self.contig_out)
    }

    pub fn peak_scratch_bytes(&self) -> usize {
        let frag_bytes: usize = self.frag_bufs.iter().map(|v| v.capacity()).sum();
        let diag_bytes: usize = self
            .diag_runs
            .iter()
            .map(|v| v.capacity() * std::mem::size_of::<DiagRun>())
            .sum();
        self.outq_buf.capacity()
            + self.spill.ovf.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + frag_bytes
            + diag_bytes
    }
}

#[inline(always)]
fn word_slice<'a>(
    code: usize,
    inline16: &'a [[u8; INLINE]],
    lens: &[u8],
    spelling: &'a [u8],
) -> &'a [u8] {
    let l = lens[code];
    if l != LONG {
        &inline16[code][..usize::from(l)]
    } else {
        long_word(&inline16[code], spelling)
    }
}

#[inline(always)]
fn append_word_seg(
    buf: &mut Vec<u8>,
    pos: &mut usize,
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) {
    let p = *pos;
    let len = lens[code];
    if len != LONG {
        let l = len as usize;
        if p + INLINE > buf.len() {
            buf.resize((buf.len() * 2).max(p + INLINE + 4096), 0);
        }
        buf[p..p + INLINE].copy_from_slice(&inline16[code]);
        *pos = p + l;
    } else {
        let w = long_word(&inline16[code], spelling);
        let l = w.len();
        if p + l + INLINE > buf.len() {
            buf.resize((buf.len() * 2).max(p + l + INLINE + 4096), 0);
        }
        buf[p..p + l].copy_from_slice(w);
        *pos = p + l;
    }
}

/// Helper to summarize a `Duration` slice's median in ms.
pub fn median_f64(mut vals: Vec<f64>) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    vals[vals.len() / 2]
}

pub fn duration_ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

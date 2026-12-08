#![forbid(unsafe_code)]

//! Selective broadword pair doubling of Open's retained map, on 8-byte self-contained records.
//!
//! A record is one `u64`: bits 0..20 the successor row, bits 20..23 the word length (`0..=CAP`
//! inline, `IND` for an indirect dictionary code), bit 23 the anchor tag, bits 24..64 the word's
//! bytes (little-endian, at most `CAP = 5`) or the indirect code. One doubling round replaces a
//! row's record by `J(J(j))` with the two words joined by `p_j | p_s << 8 len_j` whenever both are
//! inline, the joined length is at most `CAP` and the successor is not an anchor; otherwise the
//! record is kept. Every round is exact for any labelled bijection: the walk from any row emits the
//! same bytes, in fewer dependent loads, and still stops at every anchor.
//!
//! The walk mirrors `open1::walk_perm` (four lanes, 16 sampled anchors, 4 KiB slabs, chunk
//! permutation and tail stitch) with the record load and emission changed.

use crate::open2::{long_bounds, LabelledPerm, INLINE, LONG};

pub const LINK_BITS: u32 = 20;
pub const LINK: u64 = (1 << LINK_BITS) - 1;
pub const LEN_SHIFT: u32 = 20;
pub const IND: u64 = 7;
pub const TAG: u64 = 1 << 23;
pub const PAY: u32 = 24;
pub const CAP: u64 = 5;

const ANCHORS: usize = 16;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

/// Packed records plus the dictionary that indirect codes index.
#[derive(Default)]
pub struct PackedPerm {
    pub m: u32,
    pub mark: u32,
    pub rec: Vec<u64>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
    pub anchors: [u32; ANCHORS],
    pub tab: Vec<u64>,
}

#[inline(always)]
fn len_of(r: u64) -> u64 {
    (r >> LEN_SHIFT) & 7
}

/// Whether a map can be packed and walked by lanes: narrow links, at least `MIN_ROWS` rows.
pub fn fits(perm: &LabelledPerm) -> bool {
    perm.m >= MIN_ROWS && (perm.m as u64) <= LINK + 1
}

pub fn anchors_of(mark: u32, m: u32) -> [u32; ANCHORS] {
    std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    })
}

/// Per-code record bits (length and inline payload, or the indirect code): built once per map
/// from the small word table, so packing a row is one OR.
fn code_table(perm: &LabelledPerm, tab: &mut Vec<u64>) {
    tab.clear();
    tab.extend(perm.lens.iter().enumerate().map(|(code, &len)| {
        if len != LONG && u64::from(len) <= CAP {
            let w = &perm.inline16[code];
            let p = u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
            let p = p & ((1u64 << (8 * u32::from(len))) - 1);
            (u64::from(len) << LEN_SHIFT) | (p << PAY)
        } else {
            (IND << LEN_SHIFT) | ((code as u64) << PAY)
        }
    }));
}

fn header(perm: &LabelledPerm, out: &mut PackedPerm) {
    out.m = perm.m;
    out.mark = perm.mark;
    out.inline16.clone_from(&perm.inline16);
    out.lens.clone_from(&perm.lens);
    out.spelling.clone_from(&perm.spelling);
    out.anchors = anchors_of(perm.mark, perm.m);
}

/// Pack a labelled map into tagged 8-byte records (pass `pack`; one sequential pass and one
/// lookup in the per-code table).
pub fn pack(perm: &LabelledPerm, out: &mut PackedPerm) {
    let m = perm.m as usize;
    header(perm, out);
    let mut tab = std::mem::take(&mut out.tab);
    code_table(perm, &mut tab);
    out.rec.clear();
    out.rec.reserve(m);
    for u in 0..m {
        let (next, code) = perm.next_and_code(u);
        out.rec.push(u64::from(next) | tab[code as usize]);
    }
    out.tab = tab;
    for &a in &out.anchors {
        out.rec[a as usize] |= TAG;
    }
}

#[inline(always)]
fn join(r: u64, rs: u64) -> u64 {
    let (l, ls) = (len_of(r), len_of(rs));
    let ok = ((rs & TAG) == 0) & (l != IND) & (ls != IND) & (l + ls <= CAP);
    let joined = (rs & LINK)
        | ((l + ls) << LEN_SHIFT)
        | (r & TAG)
        | (((r >> PAY) | ((rs >> PAY) << ((8 * l) & 63))) << PAY);
    let mask = 0u64.wrapping_sub(u64::from(ok));
    r ^ ((joined ^ r) & mask)
}

/// Fused `pack` and the first doubling round, straight from shipped narrow edges: one sequential
/// read, one independent gather of the successor's edge and two table lookups per row.
pub fn pack_double(perm: &LabelledPerm, out: &mut PackedPerm) {
    assert!(!perm.wide);
    let m = perm.m as usize;
    header(perm, out);
    let mut tab = std::mem::take(&mut out.tab);
    code_table(perm, &mut tab);
    let marks = out.anchors;
    let edges = &perm.edges[..m];
    let (bits, mask) = (perm.bits, (1u32 << perm.bits) - 1);
    out.rec.clear();
    out.rec.reserve(m);
    for &e in edges {
        let s = e & mask;
        let es = edges[s as usize];
        let r = u64::from(s) | tab[(e >> bits) as usize];
        let s_tag = marks.iter().fold(false, |a, &x| a | (x == s));
        let rs = u64::from(es & mask) | tab[(es >> bits) as usize] | (u64::from(s_tag) << 23);
        out.rec.push(join(r, rs));
    }
    out.tab = tab;
    for &a in &out.anchors {
        out.rec[a as usize] |= TAG;
    }
}

/// One selective doubling round `dst[j] = J(J(j))` where it fits, else `J(j)`. Returns the number
/// of rows doubled. One sequential read, one independent gather and one sequential write per row,
/// branch-free.
pub fn double(src: &[u64], dst: &mut Vec<u64>) -> usize {
    dst.clear();
    dst.reserve(src.len());
    let mut doubled = 0usize;
    for &r in src {
        let rs = src[(r & LINK) as usize];
        let d = join(r, rs);
        doubled += usize::from(d != r);
        dst.push(d);
    }
    doubled
}

/// Plain one-cursor reference walk from `mark` for `n` bytes (exact for any orbit).
pub fn emit_reference(p: &PackedPerm, n: usize, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(n);
    let mut u = p.mark as usize;
    while out.len() < n {
        let r = p.rec[u];
        let l = len_of(r);
        let b;
        let w: &[u8] = if l == IND {
            let code = (r >> PAY) as usize;
            let len = p.lens[code];
            if len == LONG {
                let (s, e) = long_bounds(&p.inline16[code]);
                &p.spelling[s..e]
            } else {
                &p.inline16[code][..usize::from(len)]
            }
        } else {
            b = (r >> PAY).to_le_bytes();
            &b[..l as usize]
        };
        let rem = n - out.len();
        out.extend_from_slice(&w[..w.len().min(rem)]);
        u = (r & LINK) as usize;
    }
}

/// Count the dependent loads a walk from `mark` needs to emit `n` bytes (the visit count).
pub fn visits(p: &PackedPerm, n: usize) -> usize {
    let mut u = p.mark as usize;
    let mut bytes = 0usize;
    let mut v = 0usize;
    while bytes < n {
        let r = p.rec[u];
        let l = len_of(r);
        bytes += if l == IND {
            let code = (r >> PAY) as usize;
            let len = p.lens[code];
            if len == LONG {
                let (s, e) = long_bounds(&p.inline16[code]);
                e - s
            } else {
                usize::from(len)
            }
        } else {
            l as usize
        };
        u = (r & LINK) as usize;
        v += 1;
    }
    v
}

#[derive(Default)]
pub struct Arena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Arena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        self.slabs.push(slab);
    }

    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > MAX_TAILS {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(MAX_TAILS);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Ctx<'a> {
    rec: &'a [u64],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl Ctx<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, r: u64) {
        lane.j = (r & LINK) as u32;
        let l = len_of(r);
        let o = usize::from(lane.off);
        if l != IND && o <= SLAB - 8 {
            lane.slab[o..o + 8].copy_from_slice(&(r >> PAY).to_le_bytes());
            lane.off = (o + l as usize) as u16;
        } else {
            self.spill_word(lane, r);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, r: u64) {
        let l = len_of(r);
        let bytes = (r >> PAY).to_le_bytes();
        let mut word: &[u8] = if l == IND {
            let code = (r >> PAY) as usize;
            let len = self.lens[code];
            if len == LONG {
                let (s, e) = long_bounds(&self.inline[code]);
                &self.spelling[s..e]
            } else {
                &self.inline[code][..usize::from(len)]
            }
        } else {
            &bytes[..l as usize]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if self.rec[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    fn start(&mut self, lane: &mut Lane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let r = self.rec[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, r);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let rec = self.rec;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u64; K] = std::array::from_fn(|i| rec[j[i] as usize]);
            if e.iter().fold(0, |a, &b| a | b) & TAG != 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                j[i] = (e[i] & LINK) as u32;
                let l = len_of(e[i]);
                let o = off[i];
                if l != IND && o <= SLAB - 8 {
                    lanes[i].slab[o..o + 8].copy_from_slice(&(e[i] >> PAY).to_le_bytes());
                    off[i] = o + l as usize;
                } else if l == IND {
                    let code = (e[i] >> PAY) as usize;
                    let len = lens[code];
                    let word: &[u8] = if len == LONG {
                        let (s, en) = long_bounds(&inline[code]);
                        &spelling[s..en]
                    } else {
                        &inline[code][..usize::from(len)]
                    };
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], e[i]);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], e[i]);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| rec[j[i] as usize] & TAG != 0)
    }
}

/// Four-lane walk over packed records (tags already set by `pack` and kept by `double`).
/// Returns `true` when the lane walk finished; otherwise the reference walk produced `out`.
pub fn walk(p: &PackedPerm, n: usize, arena: &mut Arena, out: &mut Vec<u8>) -> bool {
    let m = p.m as usize;
    if p.m < MIN_ROWS {
        return fallback(p, n, out);
    }
    let anchors = p.anchors;
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve(n - out.len());
    }
    let mut lanes_vec: Vec<Lane> = (0..LANES)
        .map(|_| Lane {
            slab: arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        })
        .collect();

    let (ok, ends, tail_span) = {
        let mut ctx = Ctx {
            rec: &p.rec[..m],
            spelling: &p.spelling,
            inline: &p.inline16,
            lens: &p.lens,
            arena,
            out,
            n,
            steps: 0,
            m,
            anchors,
            ends: [u32::MAX; ANCHORS],
            tail_span: [(0, 0); ANCHORS],
            next: 0,
            bad: false,
        };
        let mut active = 0usize;
        for _ in 0..LANES {
            if ctx.start(&mut lanes_vec[active]) {
                active += 1;
            } else if ctx.bad {
                break;
            }
        }
        while active > 0 && !ctx.bad {
            let ok = match active {
                4 => ctx.run::<4>(&mut lanes_vec),
                3 => ctx.run::<3>(&mut lanes_vec),
                2 => ctx.run::<2>(&mut lanes_vec),
                _ => ctx.run::<1>(&mut lanes_vec),
            };
            if !ok {
                ctx.bad = true;
                break;
            }
            let mut i = 0;
            while i < active && !ctx.bad {
                if ctx.hit(&mut lanes_vec[i]) && !ctx.start(&mut lanes_vec[i]) {
                    active -= 1;
                    lanes_vec.swap(i, active);
                    continue;
                }
                i += 1;
            }
        }
        (!ctx.bad && ctx.next == ANCHORS, ctx.ends, ctx.tail_span)
    };

    if ok {
        let mark = p.mark;
        let mut seg_order = [0u8; ANCHORS];
        let mut cur_anchor = mark;
        let mut count = 0usize;
        let mut total_bytes = 0usize;
        let mut seg_chunks = [0usize; ANCHORS];
        for &s in &arena.chunk_seg {
            seg_chunks[s as usize] += 1;
        }
        let mut valid = true;
        while count < ANCHORS {
            let Some(seg_idx) = anchors.iter().position(|&x| x == cur_anchor) else {
                valid = false;
                break;
            };
            seg_order[count] = seg_idx as u8;
            total_bytes += seg_chunks[seg_idx] * SLAB + tail_span[seg_idx].1 as usize;
            cur_anchor = ends[seg_idx];
            count += 1;
            if cur_anchor == mark {
                break;
            }
        }
        if valid && count == ANCHORS && cur_anchor == mark && total_bytes == n {
            let n_chunks = arena.chunk_seg.len();
            let mut seg_base = [0usize; ANCHORS];
            let mut cursor = 0usize;
            for &seg_u8 in &seg_order {
                let s = seg_u8 as usize;
                seg_base[s] = cursor;
                cursor += seg_chunks[s];
            }
            arena.order.resize(n_chunks, 0);
            let mut seg_next = seg_base;
            for (ci, &seg_u8) in arena.chunk_seg.iter().enumerate() {
                let s = seg_u8 as usize;
                arena.order[seg_next[s]] = ci as u16;
                seg_next[s] += 1;
            }
            arena.visited.resize(n_chunks, false);
            arena.visited.fill(false);
            let tmp = &mut lanes_vec[0].slab;
            for start in 0..n_chunks {
                if arena.visited[start] || arena.order[start] as usize == start {
                    arena.visited[start] = true;
                    continue;
                }
                let mut dst = start;
                tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
                loop {
                    arena.visited[dst] = true;
                    let src = arena.order[dst] as usize;
                    if src == start {
                        out[dst * SLAB..(dst + 1) * SLAB].copy_from_slice(&**tmp);
                        break;
                    }
                    out.copy_within(src * SLAB..(src + 1) * SLAB, dst * SLAB);
                    dst = src;
                }
            }
            out.resize(n, 0);
            let mut write_end = n;
            let mut chunk_end = n_chunks;
            for &seg_u8 in seg_order.iter().rev() {
                let s = seg_u8 as usize;
                let (t_off, t_len) = tail_span[s];
                let tl = t_len as usize;
                if tl > 0 {
                    write_end -= tl;
                    out[write_end..write_end + tl]
                        .copy_from_slice(&arena.tails[t_off as usize..t_off as usize + tl]);
                }
                let c_cnt = seg_chunks[s];
                if c_cnt > 0 {
                    let bytes = c_cnt * SLAB;
                    chunk_end -= c_cnt;
                    write_end -= bytes;
                    if chunk_end * SLAB != write_end {
                        out.copy_within(chunk_end * SLAB..chunk_end * SLAB + bytes, write_end);
                    }
                }
            }
            for lane in lanes_vec {
                arena.return_slab(lane.slab);
            }
            return true;
        }
    }
    for lane in lanes_vec {
        arena.return_slab(lane.slab);
    }
    fallback(p, n, out)
}

fn fallback(p: &PackedPerm, n: usize, out: &mut Vec<u8>) -> bool {
    let mut ref_p = PackedPerm {
        m: p.m,
        mark: p.mark,
        rec: p.rec.iter().map(|r| r & !TAG).collect(),
        ..Default::default()
    };
    ref_p.inline16.clone_from(&p.inline16);
    ref_p.lens.clone_from(&p.lens);
    ref_p.spelling.clone_from(&p.spelling);
    emit_reference(&ref_p, n, out);
    false
}

/// Splice several single-cycle labelled maps into one cycle whose walk from the first mark emits
/// the concatenation of their outputs: rows and codes are offset, long spellings rebased, and each
/// block's edge into its mark is redirected to the next block's mark. Narrow (`!wide`) inputs;
/// output kept as `(next, code)` pairs in a wide `LabelledPerm`.
pub fn splice(parts: &[&LabelledPerm]) -> LabelledPerm {
    let mut out = LabelledPerm {
        m: 0,
        mark: parts[0].mark,
        bits: 32,
        wide: true,
        edges: Vec::new(),
        extra: Vec::new(),
        inline16: Vec::new(),
        lens: Vec::new(),
        spelling: Vec::new(),
    };
    // identical words across blocks share one code (by content)
    let mut seen: std::collections::HashMap<Vec<u8>, u32> = std::collections::HashMap::new();
    let total: u32 = parts.iter().map(|p| p.m).sum();
    let mut row0 = 0u32;
    for (k, p) in parts.iter().enumerate() {
        let remap: Vec<u32> = (0..p.lens.len())
            .map(|c| {
                let w = crate::open2::word_slice(c, &p.inline16, &p.lens, &p.spelling).to_vec();
                *seen.entry(w.clone()).or_insert_with(|| {
                    let code = out.lens.len() as u32;
                    if p.lens[c] == LONG {
                        let s0 = out.spelling.len() as u32;
                        out.spelling.extend_from_slice(&w);
                        out.inline16
                            .push(crate::open2::long_slot(s0, out.spelling.len() as u32));
                    } else {
                        out.inline16.push(p.inline16[c]);
                    }
                    out.lens.push(p.lens[c]);
                    code
                })
            })
            .collect();
        let next_mark = if k + 1 < parts.len() {
            row0 + p.m + parts[k + 1].mark
        } else {
            parts[0].mark
        };
        for u in 0..p.m as usize {
            let (nx, code) = p.next_and_code(u);
            let to = if nx == p.mark { next_mark } else { row0 + nx };
            out.edges.push(to);
            out.extra.push(remap[code as usize]);
        }
        row0 += p.m;
    }
    out.m = total;
    out
}

/// Narrow a wide labelled map into shipped `(link | code << bits)` edges when the codes fit
/// beside the links below bit 31; `None` otherwise.
pub fn narrow(p: &LabelledPerm) -> Option<LabelledPerm> {
    let bits = 32 - (p.m.max(2) - 1).leading_zeros();
    let max_code = p.lens.len().saturating_sub(1) as u64;
    if max_code > (u64::from(u32::MAX >> 1) >> bits) {
        return None;
    }
    let edges = (0..p.m as usize)
        .map(|u| {
            let (nx, code) = p.next_and_code(u);
            nx | (code << bits)
        })
        .collect();
    Some(LabelledPerm {
        m: p.m,
        mark: p.mark,
        bits,
        wide: false,
        edges,
        extra: Vec::new(),
        inline16: p.inline16.clone(),
        lens: p.lens.clone(),
        spelling: p.spelling.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open2::long_slot;

    fn lcg(s: &mut u64) -> u64 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *s >> 33
    }

    /// A single-cycle labelled map on `m` rows following `order`, with random word lengths 1..=20
    /// (some indirect inline, some long).
    fn build(order: &[u32], seed: &mut u64) -> (LabelledPerm, Vec<u8>) {
        let m = order.len();
        let mut edges = vec![0u32; m];
        let mut extra = vec![0u32; m];
        let mut inline16 = Vec::new();
        let mut lens = Vec::new();
        let mut spelling = Vec::new();
        for (i, &u) in order.iter().enumerate() {
            edges[u as usize] = order[(i + 1) % m];
            let len = 1 + (lcg(seed) % 20) as usize;
            let word: Vec<u8> = (0..len).map(|_| lcg(seed) as u8).collect();
            extra[u as usize] = lens.len() as u32;
            if len <= 15 {
                let mut s = [0u8; INLINE];
                s[..len].copy_from_slice(&word);
                inline16.push(s);
                lens.push(len as u8);
            } else {
                let s0 = spelling.len() as u32;
                spelling.extend_from_slice(&word);
                inline16.push(long_slot(s0, spelling.len() as u32));
                lens.push(LONG);
            }
        }
        let p = LabelledPerm {
            m: m as u32,
            mark: order[0],
            bits: 32,
            wide: true,
            edges,
            extra,
            inline16,
            lens,
            spelling,
        };
        let mut want = Vec::new();
        let n: usize = {
            let mut t = 0;
            let mut u = p.mark as usize;
            for _ in 0..m {
                let (nx, c) = p.next_and_code(u);
                t += crate::open2::word_slice(c as usize, &p.inline16, &p.lens, &p.spelling).len();
                u = nx as usize;
            }
            t
        };
        p.emit_reference(n, &mut want);
        (p, want)
    }

    fn check_rounds(p: &LabelledPerm, want: &[u8], rounds: usize) {
        let mut pk = PackedPerm::default();
        pack(p, &mut pk);
        let mut arena = Arena::default();
        let mut out = Vec::new();
        let mut buf = Vec::new();
        for r in 0..=rounds {
            if r > 0 {
                double(&pk.rec, &mut buf);
                std::mem::swap(&mut pk.rec, &mut buf);
            }
            let mut plain = PackedPerm {
                m: pk.m,
                mark: pk.mark,
                rec: pk.rec.iter().map(|x| x & !TAG).collect(),
                inline16: pk.inline16.clone(),
                lens: pk.lens.clone(),
                spelling: pk.spelling.clone(),
                anchors: pk.anchors,
                tab: Vec::new(),
            };
            emit_reference(&plain, want.len(), &mut out);
            assert_eq!(out, want, "reference after {r} rounds");
            walk(&pk, want.len(), &mut arena, &mut out);
            assert_eq!(out, want, "walk after {r} rounds");
            plain.rec.clear();
        }
        if !p.wide || narrow(p).is_some() {
            let q = if p.wide {
                narrow(p).unwrap()
            } else {
                p.clone()
            };
            let mut f = PackedPerm::default();
            pack_double(&q, &mut f);
            let mut d = PackedPerm::default();
            pack(&q, &mut d);
            double(&d.rec.clone(), &mut d.rec);
            assert_eq!(f.rec, d.rec, "fused equals pack+double");
            walk(&f, want.len(), &mut arena, &mut out);
            assert_eq!(out, want, "fused walk");
        }
    }

    #[test]
    fn exhaustive_small_cycles() {
        // all cyclic orders of m <= 7 rows (first element fixed by rotation, every head tried)
        let mut seed = 7u64;
        for m in 1..=7u32 {
            let mut rest: Vec<u32> = (1..m).collect();
            permute(&mut rest, 0, &mut |r| {
                let mut order = vec![0u32];
                order.extend_from_slice(r);
                for h in 0..m as usize {
                    let mut o = order.clone();
                    o.rotate_left(h);
                    let (p, want) = build(&o, &mut seed);
                    check_rounds(&p, &want, 3);
                }
            });
        }
    }

    fn permute(a: &mut Vec<u32>, k: usize, f: &mut impl FnMut(&[u32])) {
        if k == a.len() {
            f(a);
            return;
        }
        for i in k..a.len() {
            a.swap(k, i);
            permute(a, k + 1, f);
            a.swap(k, i);
        }
    }

    #[test]
    fn random_cycles_lanes() {
        let mut seed = 11u64;
        for &m in &[256u32, 257, 1000, 4099, 20000] {
            let mut order: Vec<u32> = (0..m).collect();
            for i in (1..order.len()).rev() {
                let j = (lcg(&mut seed) as usize) % (i + 1);
                order.swap(i, j);
            }
            let (p, want) = build(&order, &mut seed);
            check_rounds(&p, &want, 3);
        }
    }

    #[test]
    fn splice_concatenates() {
        let mut seed = 3u64;
        let mut parts = Vec::new();
        let mut want = Vec::new();
        for &m in &[300u32, 517, 1024] {
            let mut order: Vec<u32> = (0..m).collect();
            for i in (1..order.len()).rev() {
                let j = (lcg(&mut seed) as usize) % (i + 1);
                order.swap(i, j);
            }
            let (p, w) = build(&order, &mut seed);
            want.extend_from_slice(&w);
            parts.push(p);
        }
        let refs: Vec<&LabelledPerm> = parts.iter().collect();
        let s = splice(&refs);
        let mut out = Vec::new();
        s.emit_reference(want.len(), &mut out);
        assert_eq!(out, want);
        check_rounds(&s, &want, 2);
    }
}

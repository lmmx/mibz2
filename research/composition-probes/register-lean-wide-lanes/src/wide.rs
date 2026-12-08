#![forbid(unsafe_code)]

//! Forward-lane Open walk generalised to `K` lanes and `A` anchors, with two lane-state forms.
//!
//! - `Form::Split`: each lane's row link `j` and slab offset `off` live in two arrays (the
//!   shipped `Walk::run<K>` form, `src/open/lanes.rs`).
//! - `Form::Packed`: broadword lane state, one `u64` per lane, `off << 32 | j`; the row link is
//!   the low half (a 32-bit move feeds the load address) and the offset the high half.
//!
//! In both forms the `K` lane slabs are one contiguous `[[u8; SLAB]; KMAX]` arena, so lane `i`'s
//! slab is the arena base plus the constant `i * SLAB` once the loop is unrolled: no per-lane
//! slab pointer stays live. Emission is charged in full: lanes flush whole `SLAB` chunks into
//! `out`, segment tails go to a bounded tail buffer, and the shipped chunk permutation and
//! backward tail stitch put the block in cycle order. The step loop, the tag test and the
//! anchor sampling (`mark + k*m/A`) are the shipped ones; `K = 4, A = 16` is the shipped walk.

use crate::open2::{long_bounds, LabelledPerm, INLINE, LONG};

pub const SLAB: usize = 4 * 1024;
pub const KMAX: usize = 8;
pub const AMAX: usize = 64;
const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Split,
    Packed,
}

#[derive(Clone, Copy, Default)]
struct Meta {
    j: u32,
    off: u16,
    seg: u8,
}

/// Per-worker buffers kept across blocks: `KMAX` slabs, the chunk-to-segment list, the tails
/// (`< A * SLAB`) and the permutation scratch.
pub struct Ws {
    slabs: Box<[[u8; SLAB]; KMAX]>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u32>,
    visited: Vec<bool>,
    tmp: Box<[u8; SLAB]>,
}

impl Default for Ws {
    fn default() -> Self {
        Ws {
            slabs: vec![[0u8; SLAB]; KMAX].into_boxed_slice().try_into().unwrap(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
            tmp: vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }
}

pub fn fits(perm: &LabelledPerm, a: usize) -> bool {
    !perm.wide
        && perm.m >= MIN_ROWS
        && (perm.m as usize) >= a
        && perm.lens.len().saturating_sub(1) <= ((u32::MAX >> 1) >> perm.bits) as usize
}

struct Ctx<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    chunk_seg: &'a mut Vec<u8>,
    tails: &'a mut Vec<u8>,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    a: usize,
    anchors: [u32; AMAX],
    ends: [u32; AMAX],
    tail_span: [(u32, u16); AMAX],
    next: usize,
    bad: bool,
    iters: u64,
}

impl Ctx<'_> {
    #[cold]
    #[inline(never)]
    fn flush(&mut self, slab: &[u8; SLAB], seg: u8) -> bool {
        if self.out.len() + SLAB > self.n {
            self.bad = true;
            return false;
        }
        self.out.extend_from_slice(slab);
        self.chunk_seg.push(seg);
        true
    }

    /// One word into a lane's slab through the general path (long words, slab ends); returns
    /// the lane's new offset.
    #[cold]
    #[inline(never)]
    fn spill(&mut self, slab: &mut [u8; SLAB], seg: u8, mut off: usize, code: usize) -> usize {
        let len = self.lens[code];
        let mut word: &[u8] = if len == LONG {
            let (s, e) = long_bounds(&self.inline[code]);
            &self.spelling[s..e]
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let take = word.len().min(SLAB - off);
            slab[off..off + take].copy_from_slice(&word[..take]);
            off += take;
            word = &word[take..];
            if off == SLAB {
                if !self.flush(slab, seg) {
                    return 0;
                }
                off = 0;
            }
            if word.is_empty() {
                return off;
            }
        }
    }

    /// Whether the lane stands at a tagged row; if so its segment is closed (tail kept).
    fn hit(&mut self, slab: &mut [u8; SLAB], lane: &mut Meta) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off > 0 {
            let start = self.tails.len();
            if start + off > self.a * SLAB {
                self.bad = true;
            } else {
                self.tails.extend_from_slice(&slab[..off]);
                self.tail_span[seg] = (start as u32, off as u16);
            }
            lane.off = 0;
        }
        true
    }

    /// Give the lane the next anchor's segment; `false` when none is left.
    fn start(&mut self, slab: &mut [u8; SLAB], lane: &mut Meta) -> bool {
        loop {
            if self.next == self.a || self.bad || self.steps >= self.m {
                self.bad |= self.next < self.a;
                return false;
            }
            lane.seg = self.next as u8;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            let code = (edge >> self.bits) as usize;
            lane.j = edge & self.mask;
            let off = self.spill(slab, lane.seg, 0, code);
            lane.off = off as u16;
            self.steps += 1;
            if self.bad {
                return false;
            }
            if !self.hit(slab, lane) {
                return !self.bad;
            }
        }
    }

    /// `K` lanes in step, split state, until one reaches a tagged row.
    #[inline(never)]
    fn run_split<const K: usize>(&mut self, slabs: &mut [[u8; SLAB]; K], meta: &mut [Meta; K]) -> bool {
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| meta[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(meta[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    slabs[i][o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else {
                    off[i] = self.spill(&mut slabs[i], meta[i].seg, o, code);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        self.iters += done as u64;
        for i in 0..K {
            meta[i].j = j[i];
            meta[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    /// `K` lanes in step, broadword-packed state (`off << 32 | j`), until one reaches a tagged row.
    #[inline(never)]
    fn run_packed<const K: usize>(&mut self, slabs: &mut [[u8; SLAB]; K], meta: &mut [Meta; K]) -> bool {
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let (bits, mask) = (self.bits, self.mask);
        let mut s: [u64; K] =
            std::array::from_fn(|i| (u64::from(meta[i].off) << 32) | u64::from(meta[i].j));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[s[i] as u32 as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                let len = lens[code];
                let o = (s[i] >> 32) as usize;
                let o2 = if len != LONG && o <= SLAB - INLINE {
                    slabs[i][o..o + INLINE].copy_from_slice(&inline[code]);
                    o + usize::from(len)
                } else {
                    let o2 = self.spill(&mut slabs[i], meta[i].seg, o, code);
                    if self.bad {
                        s[i] = ((o2 as u64) << 32) | u64::from(e[i] & mask);
                        break 'walk;
                    }
                    o2
                };
                s[i] = ((o2 as u64) << 32) | u64::from(e[i] & mask);
            }
        }
        self.steps += K * done;
        self.iters += done as u64;
        for i in 0..K {
            meta[i].j = s[i] as u32;
            meta[i].off = (s[i] >> 32) as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[s[i] as u32 as usize] & TAG != 0)
    }
}

fn run_dispatch(
    ctx: &mut Ctx,
    form: Form,
    slabs: &mut [[u8; SLAB]; KMAX],
    meta: &mut [Meta; KMAX],
    active: usize,
) -> bool {
    macro_rules! go {
        ($k:literal) => {{
            let sl: &mut [[u8; SLAB]; $k] = (&mut slabs[..$k]).try_into().unwrap();
            let me: &mut [Meta; $k] = (&mut meta[..$k]).try_into().unwrap();
            match form {
                Form::Split => ctx.run_split::<$k>(sl, me),
                Form::Packed => ctx.run_packed::<$k>(sl, me),
            }
        }};
    }
    match active {
        8 => go!(8),
        7 => go!(7),
        6 => go!(6),
        5 => go!(5),
        4 => go!(4),
        3 => go!(3),
        2 => go!(2),
        _ => go!(1),
    }
}

/// Counters of one walk (for the lane-occupancy census).
#[derive(Default, Clone, Copy, Debug)]
pub struct WalkStats {
    pub fast: bool,
    pub rounds: [u64; KMAX + 1],
    /// lockstep iterations of the step loops and steps taken in them
    pub iters: u64,
    pub steps: u64,
}

/// The block's `n` bytes into `out` with `k` lanes and `a` anchors; falls back to the reference
/// walk when the fast walk does not apply or fails its bounds.
pub fn walk(
    perm: &mut LabelledPerm,
    n: usize,
    k: usize,
    a: usize,
    form: Form,
    ws: &mut Ws,
    out: &mut Vec<u8>,
) -> WalkStats {
    assert!((1..=KMAX).contains(&k) && (k..=AMAX).contains(&a));
    let mut st = WalkStats::default();
    if !fits(perm, a) {
        perm.emit_reference(n, out);
        return st;
    }
    let m = perm.m as usize;
    let mark = perm.mark;
    let mut anchors = [0u32; AMAX];
    for (kk, slot) in anchors.iter_mut().enumerate().take(a) {
        *slot = ((mark as u64 + (kk as u64 * m as u64) / a as u64) % m as u64) as u32;
    }
    for &an in &anchors[..a] {
        perm.edges[an as usize] |= TAG;
    }
    ws.chunk_seg.clear();
    ws.tails.clear();
    out.clear();
    if out.capacity() < n {
        out.reserve(n);
    }
    let mut meta = [Meta::default(); KMAX];
    let (ok, ends, tail_span) = {
        let mut ctx = Ctx {
            edges: &perm.edges[..m],
            spelling: &perm.spelling,
            inline: &perm.inline16,
            lens: &perm.lens,
            bits: perm.bits,
            mask: (1u32 << perm.bits) - 1,
            chunk_seg: &mut ws.chunk_seg,
            tails: &mut ws.tails,
            out,
            n,
            steps: 0,
            m,
            a,
            anchors,
            ends: [u32::MAX; AMAX],
            tail_span: [(0, 0); AMAX],
            next: 0,
            bad: false,
            iters: 0,
        };
        let slabs = &mut *ws.slabs;
        let mut active = 0usize;
        for _ in 0..k {
            if ctx.start(&mut slabs[active], &mut meta[active]) {
                active += 1;
            } else if ctx.bad {
                break;
            }
        }
        while active > 0 && !ctx.bad {
            st.rounds[active] += 1;
            if !run_dispatch(&mut ctx, form, slabs, &mut meta, active) {
                ctx.bad = true;
                break;
            }
            let mut i = 0;
            while i < active && !ctx.bad {
                if ctx.hit(&mut slabs[i], &mut meta[i]) && !ctx.start(&mut slabs[i], &mut meta[i]) {
                    // lane i retires with an empty slab; move the last active lane into slot i
                    active -= 1;
                    if i != active {
                        let off = usize::from(meta[active].off);
                        let (lo, hi) = slabs.split_at_mut(active);
                        lo[i][..off].copy_from_slice(&hi[0][..off]);
                        meta[i] = meta[active];
                    }
                    continue;
                }
                i += 1;
            }
        }
        st.iters = ctx.iters;
        st.steps = ctx.steps as u64;
        (!ctx.bad && ctx.next == a, ctx.ends, ctx.tail_span)
    };
    for &an in &anchors[..a] {
        perm.edges[an as usize] &= !TAG;
    }
    if ok && assemble(ws, out, n, mark, &anchors[..a], &ends[..a], &tail_span[..a]) {
        st.fast = true;
        return st;
    }
    perm.emit_reference(n, out);
    st
}

/// The shipped chunk permutation into cycle order and backward tail stitch, for `a` segments.
fn assemble(
    ws: &mut Ws,
    out: &mut Vec<u8>,
    n: usize,
    mark: u32,
    anchors: &[u32],
    ends: &[u32],
    tail_span: &[(u32, u16)],
) -> bool {
    let a = anchors.len();
    let mut seg_order = [0u8; AMAX];
    let mut seg_chunks = [0usize; AMAX];
    for &s in &ws.chunk_seg {
        seg_chunks[s as usize] += 1;
    }
    let mut cur = mark;
    let mut count = 0usize;
    let mut total = 0usize;
    while count < a {
        let Some(si) = anchors.iter().position(|&x| x == cur) else {
            return false;
        };
        seg_order[count] = si as u8;
        total += seg_chunks[si] * SLAB + tail_span[si].1 as usize;
        cur = ends[si];
        count += 1;
        if cur == mark {
            break;
        }
    }
    if !(count == a && cur == mark && total == n) {
        return false;
    }
    let n_chunks = ws.chunk_seg.len();
    let mut seg_next = [0usize; AMAX];
    let mut cursor = 0usize;
    for &s in &seg_order[..a] {
        seg_next[s as usize] = cursor;
        cursor += seg_chunks[s as usize];
    }
    ws.order.resize(n_chunks, 0);
    for (ci, &s) in ws.chunk_seg.iter().enumerate() {
        ws.order[seg_next[s as usize]] = ci as u32;
        seg_next[s as usize] += 1;
    }
    ws.visited.clear();
    ws.visited.resize(n_chunks, false);
    let tmp = &mut *ws.tmp;
    for start in 0..n_chunks {
        if ws.visited[start] || ws.order[start] as usize == start {
            ws.visited[start] = true;
            continue;
        }
        let mut dst = start;
        tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
        loop {
            ws.visited[dst] = true;
            let src = ws.order[dst] as usize;
            if src == start {
                out[dst * SLAB..(dst + 1) * SLAB].copy_from_slice(&tmp[..]);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, dst * SLAB);
            dst = src;
        }
    }
    out.resize(n, 0);
    let mut write_end = n;
    let mut chunk_end = n_chunks;
    for &s in seg_order[..a].iter().rev() {
        let s = s as usize;
        let (t_off, t_len) = tail_span[s];
        let tl = t_len as usize;
        if tl > 0 {
            write_end -= tl;
            out[write_end..write_end + tl]
                .copy_from_slice(&ws.tails[t_off as usize..t_off as usize + tl]);
        }
        let c = seg_chunks[s];
        if c > 0 {
            let bytes = c * SLAB;
            chunk_end -= c;
            write_end -= bytes;
            if chunk_end * SLAB != write_end {
                out.copy_within(chunk_end * SLAB..chunk_end * SLAB + bytes, write_end);
            }
        }
    }
    true
}

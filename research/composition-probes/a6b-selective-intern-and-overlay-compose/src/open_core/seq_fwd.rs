#![forbid(unsafe_code)]
//! Zero-`OutQ16` Forward construction & wiring engines (`#![forbid(unsafe_code)]`):
//!
//! Eliminates `OutQ16` (256-way scatter into `out`, `Spill`, and `out.resize(bound + 16, 0)`
//! pre-zeroing) while producing **bit-for-bit identical** Forward `edges[..m]` and `extra` to
//! `#2391`'s `wire_fwd_edges` / `wire_xor_edges`, feeding directly into `#2391`'s Forward
//! Dense-Anchor `V2` (`A=32/adaptive, K=12, Dual2Inl/InlLong`) walk:
//!
//! 1. **`SeqTape` (`V1_SeqDirect`, `V2_SeqL1Buf`):**
//!    - Pass 1 writes thin runs `((c as u16) << 8) | (w as u16)` sequentially into `TapeArena.tape`
//!      (`0 B` extra heap, `0 B` `OutQ16`, `0 B` `out` touch before final RLE1+CRC32).
//!    - Chimeric bailout reconstructs `ll[..pos]` in `O(pos)` linear time with zero Huffman replay.
//!    - Pass 2 sweeps `seq_tape` sequentially once with L1d-resident `[ByteCursor; 256]` (`4 KiB`),
//!      either scattering directly into `edges` (`V1_SeqDirect`) or through an `8 KiB` L1d
//!      `[[u32; 8]; 256]` write-combining staging buffer (`V2_SeqL1Buf`).
//! 2. **`Radix16` (`V3_Radix16`, `V3b_Radix16_CL64`):**
//!    - Pass 1 writes packed `u32 = (j << 8) | ((c & 0xF) << 4) | (w - 1)` into a 16-bucket flat
//!      slabbed pool (`SLAB = 256 u32 = 1 KiB`, `16` active cache lines = `1 KiB` L1d, `0 B` `out`
//!      touch, bounded peak memory `<= 4 * thin_runs + 16 KiB`).
//!    - Pass 2 processes 16 buckets sequentially (`16` active `ByteCursor`s = `256 B` + `16` active
//!      `edges` write streams = `1 KiB` L1d), either direct (`V3_Radix16`) or with a `1 KiB`
//!      cache-line staging buffer `[[u32; 16]; 16]` (`V3b_Radix16_CL64`).

use super::{split, Band, First};

const LIMIT: u32 = 16;
const RADIX_SLAB: usize = 256;
const RADIX_NONE: u32 = u32::MAX;

/// Flat 16-bucket slabbed arena for `Radix16` Pass 1 (`<= 4 * thin_runs + 16 KiB`, `0 B` `out` touch).
#[derive(Default)]
pub(super) struct Radix16Arena {
    slabs: Vec<u32>,
    next: Vec<u32>,
    head: [u32; 16],
    tail: [u32; 16],
    tail_len: [u16; 16],
    slab_count: usize,
}

impl Radix16Arena {
    pub(super) fn scratch_bytes(&self) -> usize {
        self.slabs.capacity() * 4 + self.next.capacity() * 4
    }

    pub(super) fn reset(&mut self) {
        self.head = [RADIX_NONE; 16];
        self.tail = [RADIX_NONE; 16];
        self.tail_len = [0; 16];
        self.slab_count = 0;
        // Keep slab backing allocated and hot across blocks; only grow lazily.
        self.next.clear();
    }

    #[cold]
    #[inline(never)]
    fn alloc_slab(&mut self, b: usize) -> usize {
        let id = self.slab_count;
        self.slab_count += 1;
        let need = self.slab_count * RADIX_SLAB;
        if self.slabs.len() < need {
            let grow = need.max(self.slabs.len() * 2).max(16 * RADIX_SLAB);
            self.slabs.resize(grow, 0);
        }
        self.next.push(RADIX_NONE);
        let prev = self.tail[b];
        if prev == RADIX_NONE {
            self.head[b] = id as u32;
        } else {
            self.next[prev as usize] = id as u32;
        }
        self.tail[b] = id as u32;
        self.tail_len[b] = 0;
        id
    }

    #[inline(always)]
    fn push(&mut self, b: usize, entry: u32) {
        let mut t = self.tail[b];
        let mut len = self.tail_len[b] as usize;
        if t == RADIX_NONE || len == RADIX_SLAB {
            t = self.alloc_slab(b) as u32;
            len = 0;
        }
        let base = (t as usize) * RADIX_SLAB;
        self.slabs[base + len] = entry;
        self.tail_len[b] = (len + 1) as u16;
    }

    #[inline(always)]
    fn bucket_slab_slice(&self, b: usize, slab_id: u32) -> &[u32] {
        let base = (slab_id as usize) * RADIX_SLAB;
        let len = if slab_id == self.tail[b] {
            self.tail_len[b] as usize
        } else {
            RADIX_SLAB
        };
        &self.slabs[base..base + len]
    }
}

/// Zero-`OutQ16` Pass 1 sink writing directly into `TapeArena.tape: &mut Vec<u16>`.
pub struct SeqTapePass<'a> {
    tape: &'a mut Vec<u16>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    max_m: u32,
    p: u32,
    c: u8,
    pos: u32,
    width: u32,
    pub f: First,
}

pub struct ZeroOutqDone {
    pub f: First,
    pub ns: usize,
    pub over: bool,
    pub total_pos: u32,
}

impl<'a> SeqTapePass<'a> {
    pub(super) fn new(
        tape: &'a mut Vec<u16>,
        edges: &'a mut Vec<u32>,
        p: u32,
        max_m: u32,
        cap_strips: usize,
    ) -> Self {
        tape.clear();
        Self {
            tape,
            edges,
            ns: 0,
            cap_strips,
            max_m,
            p,
            c: 0,
            pos: 0,
            width: 0,
            f: First::default(),
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_edges_vec(edges: &mut Vec<u32>, cap_strips: usize, at: usize) {
        let need = (at + 3)
            .max(2 * edges.len())
            .max(1024)
            .min(cap_strips.saturating_mul(3).max(at + 3));
        edges.reserve_exact(need.saturating_sub(edges.len()));
        edges.resize(need, 0);
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        Self::grow_edges_vec(self.edges, self.cap_strips, at);
    }

    #[inline(always)]
    fn piece(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            self.tape.push(((c as u16) << 8) | (w as u16));
            f.thin[a] += w;
            f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let f = &self.f;
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    f.thin[a] + f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked(&mut self, c: u8, pos: u32, width: u32, p: u32) {
        split(c, pos, width, p, LIMIT, |c, x, w, keep| {
            self.piece(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn take(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= LIMIT {
            self.piece(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece(c, pos, width, false, self.p);
        } else {
            self.take_marked(c, pos, width, self.p);
        }
    }

    #[inline(always)]
    fn flush_pending(&mut self) {
        if self.width != 0 {
            let (c, pos, w) = (self.c, self.pos, self.width);
            self.pos += w;
            self.width = 0;
            self.take(c, pos, w);
        }
    }

    #[inline(always)]
    pub fn push_batch(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if injective {
            if self.width != 0 {
                self.flush_pending();
            }
            let no_mark = if self.p < self.pos {
                true
            } else {
                let mut span = 0u32;
                for &pk in runs {
                    span = span.wrapping_add(pk & 0x00FF_FFFF);
                }
                self.p.wrapping_sub(self.pos) >= span
            };
            if no_mark {
                self.push_batch_nm(runs);
            } else {
                self.push_batch_mk(runs);
            }
        } else {
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if self.width == 0 {
                    self.c = c;
                    self.width = w;
                } else if c == self.c {
                    self.width += w;
                } else {
                    self.flush_pending();
                    self.c = c;
                    self.width = w;
                }
            }
        }
    }

    #[inline(never)]
    fn push_batch_nm(&mut self, runs: &[u32]) {
        self.push_batch_inner::<true>(runs);
    }

    #[cold]
    #[inline(never)]
    fn push_batch_mk(&mut self, runs: &[u32]) {
        self.push_batch_inner::<false>(runs);
    }

    #[inline(always)]
    fn push_batch_inner<const NO_MARK: bool>(&mut self, runs: &[u32]) {
        // Pre-resize tape once per batch so the hot loop writes directly into a slice
        // with zero `Vec::push` capacity-check branches (eliminating ~10M Ir / 2M Bc).
        let base_len = self.tape.len();
        let need = base_len + runs.len();
        if self.tape.capacity() < need {
            self.tape.reserve(runs.len().max(4096));
        }
        self.tape.resize(need, 0);
        let dst = &mut self.tape[base_len..need];
        let mut out_idx = 0usize;

        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for (ri, &packed) in runs.iter().enumerate() {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if w <= LIMIT {
                if !NO_MARK && p.wrapping_sub(cur) < w {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                dst[out_idx] = ((c as u16) << 8) | (w as u16);
                out_idx += 1;
                self.f.thin[usize::from(c)] += w;
                m += w;
            } else if NO_MARK || p.wrapping_sub(cur) >= w {
                let a = usize::from(c);
                if self.ns < self.cap_strips {
                    let at = 3 * self.ns;
                    if self.edges.len() < at + 3 {
                        Self::grow_edges_vec(self.edges, self.cap_strips, at);
                    }
                    self.edges[at..at + 3].copy_from_slice(&[
                        cur,
                        self.f.thin[a] + self.f.thick_rows[a],
                        (w << 8) | u32::from(c),
                    ]);
                }
                self.ns += 1;
                self.f.thick[a] += 1;
                self.f.thick_rows[a] += w;
            } else {
                // Rare marked thick strip (<= 1x per block): truncate to written prefix,
                // delegate marked strip + remaining runs in this batch via scalar piece().
                self.tape.truncate(base_len + out_idx);
                self.f.m = m;
                self.take_marked(c, cur, w, p);
                self.pos = cur + w;
                for &rem_pk in &runs[ri + 1..] {
                    let rc = (rem_pk >> 24) as u8;
                    let rw = rem_pk & 0x00FF_FFFF;
                    let rpos = self.pos;
                    self.pos += rw;
                    if rw <= LIMIT {
                        self.piece(rc, rpos, rw, true, p);
                    } else if p.wrapping_sub(rpos) >= rw {
                        self.piece(rc, rpos, rw, false, p);
                    } else {
                        self.take_marked(rc, rpos, rw, p);
                    }
                }
                return;
            }
            cur += w;
        }
        self.tape.truncate(base_len + out_idx);
        self.pos = cur;
        self.f.m = m;
    }

    #[inline]
    pub fn over(&self) -> bool {
        self.f.m > self.max_m || self.ns > self.cap_strips
    }

    pub fn finish(mut self) -> ZeroOutqDone {
        self.flush_pending();
        let over = self.f.m > self.max_m || self.ns > self.cap_strips;
        ZeroOutqDone {
            f: self.f,
            ns: self.ns,
            over,
            total_pos: self.pos,
        }
    }
}

/// Zero-`OutQ16` 16-bucket coarse-radix Pass 1 sink (`16` active cache lines = `1 KiB` L1d).
pub struct Radix16Pass<'a> {
    arena: &'a mut Radix16Arena,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    max_m: u32,
    p: u32,
    c: u8,
    pos: u32,
    width: u32,
    pub f: First,
}

impl<'a> Radix16Pass<'a> {
    pub(super) fn new(
        arena: &'a mut Radix16Arena,
        edges: &'a mut Vec<u32>,
        p: u32,
        max_m: u32,
        cap_strips: usize,
    ) -> Self {
        arena.reset();
        Self {
            arena,
            edges,
            ns: 0,
            cap_strips,
            max_m,
            p,
            c: 0,
            pos: 0,
            width: 0,
            f: First::default(),
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3).max(at + 3));
        self.edges
            .reserve_exact(need.saturating_sub(self.edges.len()));
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn piece(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            let entry = (f.m << 8) | ((u32::from(c & 0x0F)) << 4) | (w - 1);
            self.arena.push((c >> 4) as usize, entry);
            f.thin[a] += w;
            f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let f = &self.f;
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    f.thin[a] + f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked(&mut self, c: u8, pos: u32, width: u32, p: u32) {
        split(c, pos, width, p, LIMIT, |c, x, w, keep| {
            self.piece(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn take(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= LIMIT {
            self.piece(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece(c, pos, width, false, self.p);
        } else {
            self.take_marked(c, pos, width, self.p);
        }
    }

    #[inline(always)]
    fn flush_pending(&mut self) {
        if self.width != 0 {
            let (c, pos, w) = (self.c, self.pos, self.width);
            self.pos += w;
            self.width = 0;
            self.take(c, pos, w);
        }
    }

    #[inline(always)]
    pub fn push_batch(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if injective {
            if self.width != 0 {
                self.flush_pending();
            }
            let no_mark = if self.p < self.pos {
                true
            } else {
                let mut span = 0u32;
                for &pk in runs {
                    span = span.wrapping_add(pk & 0x00FF_FFFF);
                }
                self.p.wrapping_sub(self.pos) >= span
            };
            if no_mark {
                self.push_batch_nm(runs);
            } else {
                self.push_batch_mk(runs);
            }
        } else {
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if self.width == 0 {
                    self.c = c;
                    self.width = w;
                } else if c == self.c {
                    self.width += w;
                } else {
                    self.flush_pending();
                    self.c = c;
                    self.width = w;
                }
            }
        }
    }

    #[inline(never)]
    fn push_batch_nm(&mut self, runs: &[u32]) {
        self.push_batch_inner::<true>(runs);
    }

    #[cold]
    #[inline(never)]
    fn push_batch_mk(&mut self, runs: &[u32]) {
        self.push_batch_inner::<false>(runs);
    }

    #[inline(always)]
    fn push_batch_inner<const NO_MARK: bool>(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if w <= LIMIT {
                if !NO_MARK && p.wrapping_sub(cur) < w {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                let entry = (m << 8) | ((u32::from(c & 0x0F)) << 4) | (w - 1);
                self.arena.push((c >> 4) as usize, entry);
                self.f.thin[usize::from(c)] += w;
                m += w;
            } else if NO_MARK || p.wrapping_sub(cur) >= w {
                let a = usize::from(c);
                if self.ns < self.cap_strips {
                    let at = 3 * self.ns;
                    if self.edges.len() < at + 3 {
                        self.grow_edges(at);
                    }
                    self.edges[at..at + 3].copy_from_slice(&[
                        cur,
                        self.f.thin[a] + self.f.thick_rows[a],
                        (w << 8) | u32::from(c),
                    ]);
                }
                self.ns += 1;
                self.f.thick[a] += 1;
                self.f.thick_rows[a] += w;
            } else {
                self.f.m = m;
                self.take_marked(c, cur, w, p);
                m = self.f.m;
            }
            cur += w;
        }
        self.pos = cur;
        self.f.m = m;
    }

    #[inline]
    pub fn over(&self) -> bool {
        self.f.m > self.max_m || self.ns > self.cap_strips
    }

    pub fn finish(mut self) -> ZeroOutqDone {
        self.flush_pending();
        let over = self.f.m > self.max_m || self.ns > self.cap_strips;
        ZeroOutqDone {
            f: self.f,
            ns: self.ns,
            over,
            total_pos: self.pos,
        }
    }
}

/// Exact `O(pos)` linear merge reconstructing `ll[..total_pos]` and `counts[0..256]` directly from
/// `seq_tape` (`u16` thin runs) + `edges[..3*ns]` (thick strips in strictly increasing `from` order),
/// eliminating Huffman re-decode on chimeric Open bailout.
/// Returns `false` if thick strips were truncated (`ns > cap_strips`).
pub(super) fn reconstruct_ll_from_seq_tape(
    seq_tape: &[u16],
    edges_strips: &[u32],
    ns: usize,
    total_pos: usize,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> bool {
    if edges_strips.len() < 3 * ns {
        return false;
    }
    ll.clear();
    if ll.capacity() < total_pos {
        ll.reserve(total_pos - ll.capacity());
    }
    *counts = [0u32; 256];

    let mut pos = 0usize;
    let mut si = 0usize;
    let mut ti = 0usize;

    while si < ns || ti < seq_tape.len() {
        if si < ns {
            let s_from = edges_strips[3 * si] as usize;
            if s_from == pos {
                let packed = edges_strips[3 * si + 2];
                let c = (packed & 0xFF) as u8;
                let w = (packed >> 8) as usize;
                let cur = ll.len();
                ll.resize(cur + w, c);
                counts[usize::from(c)] += w as u32;
                pos += w;
                si += 1;
                continue;
            }
        }
        if ti < seq_tape.len() {
            let entry = seq_tape[ti];
            let c = (entry >> 8) as u8;
            let w = (entry & 0xFF) as usize;
            let cur = ll.len();
            ll.resize(cur + w, c);
            counts[usize::from(c)] += w as u32;
            pos += w;
            ti += 1;
        } else {
            return false;
        }
    }
    pos == total_pos
}

/// Compact 16-byte L1d-resident per-byte band cursor (`256 * 16 B = 4 KiB`, `16 * 16 B = 256 B`).
#[derive(Clone, Copy, Default)]
struct ByteCursor {
    rem: u32,
    dst: u32,
    pack: u32,
    next_band: u32,
}

#[inline(always)]
fn init_cursor(
    a: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
) -> ByteCursor {
    let b_start = cursors[a];
    let b_end = if a + 1 < 256 {
        cursors[a + 1]
    } else {
        bands.len()
    };
    if b_start >= b_end {
        return ByteCursor::default();
    }
    let k0 = if b_start == 0 {
        0
    } else {
        bands[b_start - 1].end()
    };
    let b0 = bands[b_start];
    let code = b0.code();
    ByteCursor {
        rem: b0.end() - k0,
        dst: b0.dst(),
        pack: if wide { code } else { code << bits },
        next_band: (b_start + 1) as u32,
    }
}

#[inline(always)]
fn advance_cursor(cur: &mut ByteCursor, bands: &[Band], bits: u32, wide: bool) {
    let idx = cur.next_band as usize;
    let k_prev = bands[idx - 1].end();
    let b = bands[idx];
    let code = b.code();
    cur.rem = b.end() - k_prev;
    cur.dst = b.dst();
    cur.pack = if wide { code } else { code << bits };
    cur.next_band = (idx + 1) as u32;
}

/// Write `w` consecutive Forward edges `edges[d + t] = pack | (j + t)` (narrow mode).
#[inline(always)]
fn write_run_narrow(edges: &mut [u32], d: usize, j: u32, w: u32, pack: u32) {
    if w == 1 {
        edges[d] = pack | j;
    } else if w == 2 {
        let s = &mut edges[d..d + 2];
        s[0] = pack | j;
        s[1] = pack | (j + 1);
    } else {
        let s = &mut edges[d..d + w as usize];
        let mut val = pack | j;
        for slot in s.iter_mut() {
            *slot = val;
            val += 1;
        }
    }
}

#[cold]
#[inline(never)]
fn wire_cross_band_narrow(
    cur: &mut ByteCursor,
    bands: &[Band],
    bits: u32,
    edges: &mut [u32],
    mut j: u32,
    mut w: u32,
) {
    while w > 0 {
        if cur.rem == 0 {
            advance_cursor(cur, bands, bits, false);
        }
        let take = w.min(cur.rem);
        write_run_narrow(edges, cur.dst as usize, j, take, cur.pack);
        cur.dst += take;
        cur.rem -= take;
        j += take;
        w -= take;
    }
}

#[cold]
#[inline(never)]
fn wire_wide_run(
    cur: &mut ByteCursor,
    bands: &[Band],
    bits: u32,
    edges: &mut [u32],
    extra: &mut [u32],
    mut j: u32,
    mut w: u32,
) {
    while w > 0 {
        if cur.rem == 0 {
            advance_cursor(cur, bands, bits, true);
        }
        let take = w.min(cur.rem);
        let d = cur.dst as usize;
        let code = cur.pack;
        let es = &mut edges[d..d + take as usize];
        let ex = &mut extra[d..d + take as usize];
        for t in 0..take as usize {
            es[t] = j + t as u32;
            ex[t] = code;
        }
        cur.dst += take;
        cur.rem -= take;
        j += take;
        w -= take;
    }
}

/// **V1 (`SeqDirect`):** Sweeps `seq_tape` sequentially once with `4 KiB` L1d `[ByteCursor; 256]`,
/// scattering Forward edges directly into `edges[dst..dst+w]`.
#[inline(never)]
pub(super) fn wire_fwd_seq_direct(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, wide));
    let mut j = 0u32;

    if !wide {
        for &entry in seq_tape {
            let a = (entry >> 8) as usize;
            let w = (entry & 0xFF) as u32;
            let cur = &mut state[a];
            if w <= cur.rem {
                write_run_narrow(edges, cur.dst as usize, j, w, cur.pack);
                cur.dst += w;
                cur.rem -= w;
            } else {
                wire_cross_band_narrow(cur, bands, bits, edges, j, w);
            }
            j += w;
        }
    } else {
        for &entry in seq_tape {
            let a = (entry >> 8) as usize;
            let w = (entry & 0xFF) as u32;
            let cur = &mut state[a];
            wire_wide_run(cur, bands, bits, edges, extra, j, w);
            j += w;
        }
    }
}

/// **V2 (`SeqL1Buf`):** Sweeps `seq_tape` sequentially once, staging narrow Forward edges in an
/// `8 KiB` L1d-resident `[[u32; 8]; 256]` write-combining buffer and flushing contiguous 32 B bursts
/// into `edges[dst..dst+8]`.
#[inline(never)]
pub(super) fn wire_fwd_seq_l1buf(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_seq_direct(seq_tape, bands, cursors, bits, true, edges, extra);
        return;
    }
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, false));
    let mut stage = [[0u32; 8]; 256];
    let mut lens = [0u8; 256];
    let mut j = 0u32;

    for &entry in seq_tape {
        let a = (entry >> 8) as usize;
        let w = (entry & 0xFF) as u32;
        let cur = &mut state[a];
        if w <= cur.rem {
            let blen = lens[a] as usize;
            let p = cur.pack;
            if w == 1 {
                stage[a][blen] = p | j;
                let nlen = blen + 1;
                if nlen == 8 {
                    let d = cur.dst as usize;
                    edges[d..d + 8].copy_from_slice(&stage[a]);
                    cur.dst += 8;
                    lens[a] = 0;
                } else {
                    lens[a] = nlen as u8;
                }
                cur.rem -= 1;
            } else if blen + (w as usize) <= 8 {
                let s = &mut stage[a][blen..blen + w as usize];
                let mut val = p | j;
                for slot in s.iter_mut() {
                    *slot = val;
                    val += 1;
                }
                let nlen = blen + w as usize;
                if nlen == 8 {
                    let d = cur.dst as usize;
                    edges[d..d + 8].copy_from_slice(&stage[a]);
                    cur.dst += 8;
                    lens[a] = 0;
                } else {
                    lens[a] = nlen as u8;
                }
                cur.rem -= w;
            } else {
                // Flush pending stage, then either write large run directly or refill stage.
                if blen > 0 {
                    let d = cur.dst as usize;
                    edges[d..d + blen].copy_from_slice(&stage[a][..blen]);
                    cur.dst += blen as u32;
                    lens[a] = 0;
                }
                if w >= 8 {
                    write_run_narrow(edges, cur.dst as usize, j, w, p);
                    cur.dst += w;
                } else {
                    let s = &mut stage[a][..w as usize];
                    let mut val = p | j;
                    for slot in s.iter_mut() {
                        *slot = val;
                        val += 1;
                    }
                    lens[a] = w as u8;
                }
                cur.rem -= w;
            }
        } else {
            let blen = lens[a] as usize;
            if blen > 0 {
                let d = cur.dst as usize;
                edges[d..d + blen].copy_from_slice(&stage[a][..blen]);
                cur.dst += blen as u32;
                lens[a] = 0;
            }
            wire_cross_band_narrow(cur, bands, bits, edges, j, w);
        }
        j += w;
    }

    // Flush residual staged entries across all 256 buckets.
    for a in 0..256 {
        let blen = lens[a] as usize;
        if blen > 0 {
            let d = state[a].dst as usize;
            edges[d..d + blen].copy_from_slice(&stage[a][..blen]);
        }
    }
}

/// **V3 (`Radix16`):** Processes 16 coarse buckets (`c >> 4`) sequentially. Only `16` byte cursors
/// (`256 B`) and `16` contiguous `edges` write streams (`1 KiB` L1d) are active at once.
#[inline(never)]
pub(super) fn wire_fwd_radix16(
    arena: &Radix16Arena,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    for hi in 0..16usize {
        let mut slab_id = arena.head[hi];
        if slab_id == RADIX_NONE {
            continue;
        }
        let base_a = hi << 4;
        let mut state: [ByteCursor; 16] =
            std::array::from_fn(|lo| init_cursor(base_a | lo, bands, cursors, bits, wide));
        if !wide {
            while slab_id != RADIX_NONE {
                for &entry in arena.bucket_slab_slice(hi, slab_id) {
                    let j = entry >> 8;
                    let lo = ((entry >> 4) & 0x0F) as usize;
                    let w = (entry & 0x0F) + 1;
                    let cur = &mut state[lo];
                    if w <= cur.rem {
                        write_run_narrow(edges, cur.dst as usize, j, w, cur.pack);
                        cur.dst += w;
                        cur.rem -= w;
                    } else {
                        wire_cross_band_narrow(cur, bands, bits, edges, j, w);
                    }
                }
                slab_id = arena.next[slab_id as usize];
            }
        } else {
            while slab_id != RADIX_NONE {
                for &entry in arena.bucket_slab_slice(hi, slab_id) {
                    let j = entry >> 8;
                    let lo = ((entry >> 4) & 0x0F) as usize;
                    let w = (entry & 0x0F) + 1;
                    let cur = &mut state[lo];
                    wire_wide_run(cur, bands, bits, edges, extra, j, w);
                }
                slab_id = arena.next[slab_id as usize];
            }
        }
    }
}

/// **V3b (`Radix16_CL64`):** `Radix16` with a `1 KiB` (`[[u32; 16]; 16]`) full-cache-line (64 B)
/// write-combining staging buffer per nibble byte, flushing full 64 B bursts into 16 `edges` streams.
#[inline(never)]
pub(super) fn wire_fwd_radix16_cl64(
    arena: &Radix16Arena,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_radix16(arena, bands, cursors, bits, true, edges, extra);
        return;
    }
    for hi in 0..16usize {
        let mut slab_id = arena.head[hi];
        if slab_id == RADIX_NONE {
            continue;
        }
        let base_a = hi << 4;
        let mut state: [ByteCursor; 16] =
            std::array::from_fn(|lo| init_cursor(base_a | lo, bands, cursors, bits, false));
        let mut stage = [[0u32; 16]; 16];
        let mut lens = [0u8; 16];

        while slab_id != RADIX_NONE {
            for &entry in arena.bucket_slab_slice(hi, slab_id) {
                let j = entry >> 8;
                let lo = ((entry >> 4) & 0x0F) as usize;
                let w = (entry & 0x0F) + 1;
                let cur = &mut state[lo];
                if w <= cur.rem {
                    let blen = lens[lo] as usize;
                    let p = cur.pack;
                    if w == 1 {
                        stage[lo][blen] = p | j;
                        let nlen = blen + 1;
                        if nlen == 16 {
                            let d = cur.dst as usize;
                            edges[d..d + 16].copy_from_slice(&stage[lo]);
                            cur.dst += 16;
                            lens[lo] = 0;
                        } else {
                            lens[lo] = nlen as u8;
                        }
                        cur.rem -= 1;
                    } else if blen + (w as usize) <= 16 {
                        let s = &mut stage[lo][blen..blen + w as usize];
                        let mut val = p | j;
                        for slot in s.iter_mut() {
                            *slot = val;
                            val += 1;
                        }
                        let nlen = blen + w as usize;
                        if nlen == 16 {
                            let d = cur.dst as usize;
                            edges[d..d + 16].copy_from_slice(&stage[lo]);
                            cur.dst += 16;
                            lens[lo] = 0;
                        } else {
                            lens[lo] = nlen as u8;
                        }
                        cur.rem -= w;
                    } else {
                        if blen > 0 {
                            let d = cur.dst as usize;
                            edges[d..d + blen].copy_from_slice(&stage[lo][..blen]);
                            cur.dst += blen as u32;
                            lens[lo] = 0;
                        }
                        if w == 16 {
                            write_run_narrow(edges, cur.dst as usize, j, 16, p);
                            cur.dst += 16;
                        } else {
                            let s = &mut stage[lo][..w as usize];
                            let mut val = p | j;
                            for slot in s.iter_mut() {
                                *slot = val;
                                val += 1;
                            }
                            lens[lo] = w as u8;
                        }
                        cur.rem -= w;
                    }
                } else {
                    let blen = lens[lo] as usize;
                    if blen > 0 {
                        let d = cur.dst as usize;
                        edges[d..d + blen].copy_from_slice(&stage[lo][..blen]);
                        cur.dst += blen as u32;
                        lens[lo] = 0;
                    }
                    wire_cross_band_narrow(cur, bands, bits, edges, j, w);
                }
            }
            slab_id = arena.next[slab_id as usize];
        }

        for lo in 0..16 {
            let blen = lens[lo] as usize;
            if blen > 0 {
                let d = state[lo].dst as usize;
                edges[d..d + blen].copy_from_slice(&stage[lo][..blen]);
            }
        }
    }
}

/// Rare `!lanes::fits` bidirectional XOR wiring directly from `seq_tape` (`m >= 65_536 && !wide`).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn wire_xor_seq(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, false));
    let mut predecessor = mark;
    let mut j = 0u32;

    for &entry in seq_tape {
        let a = (entry >> 8) as usize;
        let mut w = (entry & 0xFF) as u32;
        let cur = &mut state[a];
        while w > 0 {
            if cur.rem == 0 {
                advance_cursor(cur, bands, bits, false);
            }
            let take = w.min(cur.rem);
            let d = cur.dst;
            let p = cur.pack;
            for t in 0..take {
                let src = d + t;
                let dst = j + t;
                edges[src as usize] ^= p | dst;
                edges[dst as usize] ^= src;
                if dst == mark {
                    predecessor = src;
                }
            }
            cur.dst += take;
            cur.rem -= take;
            j += take;
            w -= take;
        }
    }
    predecessor
}

/// Rare `!lanes::fits` bidirectional XOR wiring directly from `Radix16Arena`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn wire_xor_radix16(
    arena: &Radix16Arena,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let mut predecessor = mark;
    for hi in 0..16usize {
        let mut slab_id = arena.head[hi];
        if slab_id == RADIX_NONE {
            continue;
        }
        let base_a = hi << 4;
        let mut state: [ByteCursor; 16] =
            std::array::from_fn(|lo| init_cursor(base_a | lo, bands, cursors, bits, false));
        while slab_id != RADIX_NONE {
            for &entry in arena.bucket_slab_slice(hi, slab_id) {
                let mut j = entry >> 8;
                let lo = ((entry >> 4) & 0x0F) as usize;
                let mut w = (entry & 0x0F) + 1;
                let cur = &mut state[lo];
                while w > 0 {
                    if cur.rem == 0 {
                        advance_cursor(cur, bands, bits, false);
                    }
                    let take = w.min(cur.rem);
                    let d = cur.dst;
                    let p = cur.pack;
                    for t in 0..take {
                        let src = d + t;
                        let dst = j + t;
                        edges[src as usize] ^= p | dst;
                        edges[dst as usize] ^= src;
                        if dst == mark {
                            predecessor = src;
                        }
                    }
                    cur.dst += take;
                    cur.rem -= take;
                    j += take;
                    w -= take;
                }
            }
            slab_id = arena.next[slab_id as usize];
        }
    }
    predecessor
}

/// Stage 2 Rescue (`V5a_SeqB4`): branchless 16-byte (4 × `u32`) overwriting store for `w <= 4`
/// whenever `cur.rem >= 4`, eliminating `w = 1/2/3/4` branch mispredictions (`Bcm`).
#[inline(never)]
pub(super) fn wire_fwd_seq_b4(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_seq_direct(seq_tape, bands, cursors, bits, true, edges, extra);
        return;
    }
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, false));
    let mut j = 0u32;

    for &entry in seq_tape {
        let a = (entry >> 8) as usize;
        let w = (entry & 0xFF) as u32;
        let cur = &mut state[a];
        if cur.rem >= 4 {
            let d = cur.dst as usize;
            let base = cur.pack | j;
            edges[d..d + 4].copy_from_slice(&[base, base + 1, base + 2, base + 3]);
            if w <= 4 {
                cur.dst += w;
                cur.rem -= w;
                j += w;
                continue;
            }
            if w <= cur.rem {
                let mut t = 4usize;
                let w_us = w as usize;
                while t + 4 <= w_us {
                    let b = base + t as u32;
                    edges[d + t..d + t + 4].copy_from_slice(&[b, b + 1, b + 2, b + 3]);
                    t += 4;
                }
                while t < w_us {
                    edges[d + t] = base + t as u32;
                    t += 1;
                }
                cur.dst += w;
                cur.rem -= w;
                j += w;
                continue;
            }
        }
        wire_cross_band_narrow(cur, bands, bits, edges, j, w);
        j += w;
    }
}

/// Stage 2 Rescue (`V5b_SeqB8`): branchless 32-byte (8 × `u32`) overwriting store for `w <= 8`
/// whenever `cur.rem >= 8` (~97% of thin runs, virtually zero `Bcm`).
#[inline(never)]
pub(super) fn wire_fwd_seq_b8(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_seq_direct(seq_tape, bands, cursors, bits, true, edges, extra);
        return;
    }
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, false));
    let mut j = 0u32;

    for &entry in seq_tape {
        let a = (entry >> 8) as usize;
        let w = (entry & 0xFF) as u32;
        let cur = &mut state[a];
        if cur.rem >= 8 {
            let d = cur.dst as usize;
            let base = cur.pack | j;
            edges[d..d + 8].copy_from_slice(&[
                base,
                base + 1,
                base + 2,
                base + 3,
                base + 4,
                base + 5,
                base + 6,
                base + 7,
            ]);
            if w <= 8 {
                cur.dst += w;
                cur.rem -= w;
                j += w;
                continue;
            }
            if cur.rem >= 16 {
                let b8 = base + 8;
                edges[d + 8..d + 16].copy_from_slice(&[
                    b8,
                    b8 + 1,
                    b8 + 2,
                    b8 + 3,
                    b8 + 4,
                    b8 + 5,
                    b8 + 6,
                    b8 + 7,
                ]);
                cur.dst += w;
                cur.rem -= w;
                j += w;
                continue;
            }
            if w <= cur.rem {
                let s = &mut edges[d + 8..d + w as usize];
                let mut v = base + 8;
                for slot in s.iter_mut() {
                    *slot = v;
                    v += 1;
                }
                cur.dst += w;
                cur.rem -= w;
                j += w;
                continue;
            }
        }
        wire_cross_band_narrow(cur, bands, bits, edges, j, w);
        j += w;
    }
}

/// Stage 2 Rescue (`V5c_SeqB16`): 100% branchless on `w` (64-byte = 16 × `u32` overwriting store
/// whenever `cur.rem >= 16`; single predictable branch per run).
#[inline(never)]
pub(super) fn wire_fwd_seq_b16(
    seq_tape: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_seq_direct(seq_tape, bands, cursors, bits, true, edges, extra);
        return;
    }
    let mut state: [ByteCursor; 256] =
        std::array::from_fn(|a| init_cursor(a, bands, cursors, bits, false));
    let mut j = 0u32;

    for &entry in seq_tape {
        let a = (entry >> 8) as usize;
        let w = (entry & 0xFF) as u32;
        let cur = &mut state[a];
        if cur.rem >= 16 {
            let d = cur.dst as usize;
            let base = cur.pack | j;
            edges[d..d + 16].copy_from_slice(&[
                base,
                base + 1,
                base + 2,
                base + 3,
                base + 4,
                base + 5,
                base + 6,
                base + 7,
                base + 8,
                base + 9,
                base + 10,
                base + 11,
                base + 12,
                base + 13,
                base + 14,
                base + 15,
            ]);
            cur.dst += w;
            cur.rem -= w;
            j += w;
            continue;
        }
        wire_cross_band_narrow(cur, bands, bits, edges, j, w);
        j += w;
    }
}

/// Stage 2 Rescue (`V5d_Radix16B8`): 16-bucket coarse radix + branchless 32-byte (8 × `u32`) stores.
#[inline(never)]
pub(super) fn wire_fwd_radix16_b8(
    arena: &Radix16Arena,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if wide {
        wire_fwd_radix16(arena, bands, cursors, bits, true, edges, extra);
        return;
    }
    for hi in 0..16usize {
        let mut slab_id = arena.head[hi];
        if slab_id == RADIX_NONE {
            continue;
        }
        let base_a = hi << 4;
        let mut state: [ByteCursor; 16] =
            std::array::from_fn(|lo| init_cursor(base_a | lo, bands, cursors, bits, false));
        while slab_id != RADIX_NONE {
            for &entry in arena.bucket_slab_slice(hi, slab_id) {
                let j = entry >> 8;
                let lo = ((entry >> 4) & 0x0F) as usize;
                let w = (entry & 0x0F) + 1;
                let cur = &mut state[lo];
                if cur.rem >= 8 {
                    let d = cur.dst as usize;
                    let base = cur.pack | j;
                    edges[d..d + 8].copy_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base + 3,
                        base + 4,
                        base + 5,
                        base + 6,
                        base + 7,
                    ]);
                    if w <= 8 {
                        cur.dst += w;
                        cur.rem -= w;
                        continue;
                    }
                    if cur.rem >= 16 {
                        let b8 = base + 8;
                        edges[d + 8..d + 16].copy_from_slice(&[
                            b8,
                            b8 + 1,
                            b8 + 2,
                            b8 + 3,
                            b8 + 4,
                            b8 + 5,
                            b8 + 6,
                            b8 + 7,
                        ]);
                        cur.dst += w;
                        cur.rem -= w;
                        continue;
                    }
                }
                wire_cross_band_narrow(cur, bands, bits, edges, j, w);
            }
            slab_id = arena.next[slab_id as usize];
        }
    }
}

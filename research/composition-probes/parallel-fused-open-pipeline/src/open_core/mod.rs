#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` adaptation of `mibz2`'s `OpenCells` kernel
//! (`src/open.rs` + `endpoint.rs` + `outq.rs` + `lanes.rs`) that accepts packed maximal
//! `(c << 24) | width` runs directly — both in batch mode (`P1_maxruns_open`) and streamed
//! chunk-by-chunk from 4 KiB L1d Huffman+MTF chunks (`P2_stream_open_bailout`) with zero
//! `Vec<u16>`, zero `CAP=127` splitting/re-merging, and zero `within_cap` pre-scan.

#[allow(dead_code)]
mod endpoint;
mod lanes;
#[allow(dead_code, clippy::chunks_exact_to_as_chunks, clippy::manual_is_multiple_of)]
mod outq;

pub const LIMIT: u32 = 16;
pub const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    #[inline]
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

/// Open admission policy: admits all `r/n < 0.10` outright (`Cap::NONE`, including ultra-sparse
/// `runs`/`pattern`/`onebyte` where `m` is tiny) and `0.10 <= r/n < 0.21` under `Cap::dense(n)`.
#[inline]
pub fn open_cap(cap127_recs: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        None
    } else if cap127_recs * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if cap127_recs * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Counts {
    pub open_nodes: usize,
    pub steps: usize,
    pub rules: usize,
    pub n: usize,
    pub runs: usize,
    pub retained: usize,
    pub thick: usize,
    pub bands: usize,
    pub words: usize,
    pub copies: usize,
    pub traced: usize,
    pub thick_area: usize,
    pub unit_work: usize,
    pub longest: usize,
    pub table_bytes: usize,
    pub spirals: bool,
}

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[derive(Clone, Copy)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            mark_byte: 0,
            runs: 0,
        }
    }
}

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[inline(always)]
fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

/// Guarded `OutQ16` first-pass writer (`FOLD_CHUNK = 1008`, `FOLD_STRIDE = 1024`).
pub struct StreamPass<'a> {
    queues: outq::QueuesOf<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    p: u32,
    c: u8,
    pos: u32,
    width: u32,
    pub f: First,
}

pub struct StreamPassDone {
    pub f: First,
    pub ns: usize,
    pub over: bool,
    heads: outq::Heads,
}

impl<'a> StreamPass<'a> {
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
    fn piece(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            self.queues.push(a, f.m, w, &f.thin);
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

    /// Consume a batch of packed `(c << 24) | width` maximal runs directly into `OutQ16` + `edges`.
    /// When `injective` is true (100% of standard bzip2 blocks), adjacent runs have distinct bytes
    /// and the hot loop uses hoisted `m`, hoisted `NO_EPOCH`, and `push_thin_fast`.
    #[inline(always)]
    pub fn push_batch(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if injective {
            // Even with injective seq_to_unseq, two chunks can in theory emit the same byte across
            // a chunk boundary ONLY if a scalar fallback split a run; handle safely if pending.
            if self.width != 0 {
                self.flush_pending();
            }
            let no_epoch = (self.f.m & 0xFFFF) + (runs.len() as u32) * LIMIT < (1 << 16);
            if no_epoch {
                self.push_batch_no_epoch(runs);
            } else {
                self.push_batch_epoch(runs);
            }
        } else {
            self.push_batch_merging(runs);
        }
    }

    #[inline(never)]
    fn push_batch_no_epoch(&mut self, runs: &[u32]) {
        self.push_batch_inner::<true>(runs);
    }

    #[cold]
    #[inline(never)]
    fn push_batch_epoch(&mut self, runs: &[u32]) {
        self.push_batch_inner::<false>(runs);
    }

    #[inline(always)]
    fn push_batch_inner<const NO_EPOCH: bool>(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= LIMIT {
                let a = usize::from(c);
                if p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues
                    .push_thin_fast::<NO_EPOCH>(a, m, width, &self.f.thin);
                self.f.thin[a] += width;
                m += width;
            } else if p.wrapping_sub(cur) >= width {
                self.piece(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked(c, cur, width, p);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    #[cold]
    #[inline(never)]
    fn push_batch_merging(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut pc = self.c;
        let mut pw = self.width;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if c == pc && pw != 0 {
                pw += width;
            } else {
                if pw != 0 {
                    self.take(pc, cur, pw);
                    cur += pw;
                }
                pc = c;
                pw = width;
            }
        }
        self.pos = cur;
        self.c = pc;
        self.width = pw;
    }

    #[inline]
    pub fn over(&self) -> bool {
        self.queues.over() || self.ns > self.cap_strips
    }

    pub fn finish(mut self) -> StreamPassDone {
        self.flush_pending();
        let heads = self.queues.heads();
        let over = self.queues.over();
        StreamPassDone {
            f: self.f,
            ns: self.ns,
            over,
            heads,
        }
    }
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    predecessor: Option<u32>,
    spill: outq::Spill,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
}

/// Borrowed reusable buffers needed to lazily start a `StreamPass` after the prefix probe.
pub struct StreamParts<'a> {
    out: &'a mut [u8],
    spill: &'a mut outq::Spill,
    edges: &'a mut Vec<u32>,
}

impl<'a> StreamPass<'a> {
    pub fn from_parts(
        parts: StreamParts<'a>,
        p: u32,
        max_m: u32,
        cap_strips: usize,
    ) -> Self {
        StreamPass {
            queues: outq::QueuesOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                parts.out,
                parts.spill,
                max_m,
            ),
            edges: parts.edges,
            ns: 0,
            cap_strips,
            p,
            c: 0,
            pos: 0,
            width: 0,
            f: First::default(),
        }
    }
}

impl Kernel {
    /// Prepare `out` and return borrowed parts so a streaming sink can lazily start `OutQ16`
    /// only after the prefix probe confirms an Open-regime block (zero work on `text`/`random`).
    pub fn stream_parts<'a>(&'a mut self, out: &'a mut Vec<u8>, bound: usize) -> StreamParts<'a> {
        let room = bound + bound / 16 + 64;
        if out.capacity() < room {
            out.reserve_exact(room - out.len());
        }
        out.resize(bound + INLINE, 0);
        StreamParts {
            out: &mut out[..],
            spill: &mut self.spill,
            edges: &mut self.edges,
        }
    }

    /// Prepare `out` and open a streaming `OutQ16` first pass directly over `out`.
    pub fn begin_stream<'a>(
        &'a mut self,
        out: &'a mut Vec<u8>,
        bound: usize,
        p: u32,
        max_m: u32,
        cap_strips: usize,
    ) -> StreamPass<'a> {
        let parts = self.stream_parts(out, bound);
        StreamPass::from_parts(parts, p, max_m, cap_strips)
    }

    /// Complete `endpoint` induction, edge wiring, and 4-lane bounded-slab forward walk from a
    /// finished `StreamPassDone`. Returns `false` if `cap` rejects the block (chimeric fallback).
    pub fn finish_stream(
        &mut self,
        done: StreamPassDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return false;
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return false;
        }
        let (stats, mark, bits) = self.finish_induced(&done.f, done.ns, n as u32, &out[..], &done.heads);
        self.walk(n, stats.retained, mark, bits, out);
        true
    }

    /// Fast 1-pass cap check directly over packed `(c << 24) | width` maximal runs (`< 0.08 ms`
    /// on 120k runs): avoids running `OutQ16` Pass 1 on rejected dense `text` blocks (`0.10 <= r/n < 0.21`).
    #[inline]
    fn within_cap_maxruns(runs: &[u32], p: u32, cap: Cap) -> bool {
        let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
        for &packed in runs {
            let width = packed & 0x00FF_FFFF;
            if width <= LIMIT {
                m += width;
            } else if p.wrapping_sub(pos) >= width {
                ns += 1;
            } else {
                m += 1;
                ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
            }
            if m > cap.m || ns > cap.strips {
                return false;
            }
            pos += width;
        }
        true
    }

    /// `P1_maxruns_open`: directly run Open on a complete `Vec<u32>` of packed maximal runs
    /// (`(c << 24) | width`), skipping `CAP=127` expansion and `maximal` re-merge.
    pub fn run_from_maxruns(
        &mut self,
        runs: &[u32],
        injective: bool,
        cap127_recs: usize,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return false;
        };
        if cap.m != u32::MAX && injective && !Self::within_cap_maxruns(runs, p, cap) {
            return false;
        }
        let cap_strips = cap.strips.min(n / (LIMIT as usize + 1) + 2);
        let max_m = cap.m.min(n as u32);
        let done = {
            let mut pass = self.begin_stream(out, n, p, max_m, cap_strips);
            // Push in 512-run sub-batches so `no_epoch` hoisting succeeds on ~87.5% of batches.
            for chunk in runs.chunks(512) {
                pass.push_batch(chunk, injective);
                if pass.over() {
                    return false;
                }
            }
            pass.finish()
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return false;
        }
        let (stats, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &out[..], &done.heads);
        self.walk(n, stats.retained, mark, bits, out);
        true
    }

    fn finish_induced(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        out: &[u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs,
        } = *f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        debug_assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);
        let need = self.arena_words(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let cursors = self.induced(ns, n, &thin, &mut stats);
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if !wide && m >= 65_536 && xor {
            self.predecessor = Some(wire_xor_edges::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                m as usize,
                mark,
                mark_byte,
                bits,
                &mut self.edges,
            ));
        } else {
            wire_fwd_edges::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }
        (stats, mark, bits)
    }

    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else if let Some(before) = self.predecessor {
            emit_bidirectional(
                &self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                before,
                bits,
                out,
            );
        } else {
            emit(
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    mark_byte: u8,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let cells = std::cell::Cell::from_mut(edges).as_slice_of_cells();
    let mut predecessor = mark;
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue =
            outq::XorReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a, cells, mark, mark_byte);
        for &band in bslice {
            let bend = band.end();
            queue.wire_xor(
                band.dst() as usize,
                (bend - k) as usize,
                band.code() << bits,
                &mut predecessor,
            );
            k = bend;
        }
    }
    predecessor
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            k = bend;
        }
    }
}

fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

#[allow(clippy::too_many_arguments)]
fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let len = lens[code];
        if len != LONG {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
fn emit_bidirectional(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    before: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mask = (1 << bits) - 1;
    let (mut prev, mut front) = (before, mark);
    let (mut back, mut next) = (before, mark);
    let (mut lo, mut hi) = (0, n);
    for pair in 0..=edges.len() / 2 {
        if lo == hi || (pair != 0 && front == next) {
            break;
        }
        let ef = edges[front as usize];
        let cf = (ef >> bits) as usize;
        let single = front == back;
        let lf = lens[cf];
        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }
        if single {
            break;
        }
        let eb = edges[back as usize];
        let cb = (eb >> bits) as usize;
        let lb = lens[cb];
        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }
        (prev, front) = (front, (ef & mask) ^ prev);
        (next, back) = (back, (eb & mask) ^ next);
    }
    if lo < hi {
        out.copy_within(hi..n, lo);
        out.truncate(lo + (n - hi));
        repeat(n, out);
    } else {
        out.truncate(n);
    }
}

fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

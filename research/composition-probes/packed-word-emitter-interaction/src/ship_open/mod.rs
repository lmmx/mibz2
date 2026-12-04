#![forbid(unsafe_code)]

//! Exact shipped `OpenCells` construction front-end (`OutQ16` Pass 1 + `endpoint.rs` induced
//! elimination + `wire_fwd_edges` + `OpenCells::cap` + `within_cap` + `invert_in_place`
//! delegation to `Segmented`), parameterized strictly over our 3 × 4 factorial `(EMITTER, WORD_MODE)`.

pub mod endpoint;
#[allow(dead_code)]
pub mod outq;

use crate::emitters::{
    emit_fallback, fits_emitter, walk_chunk8, walk_coupled4, walk_tape8, walk_tape8_v2,
    EmitterArenas, WordsView, EMIT_CHUNK8, EMIT_COUPLED4, EMIT_TAPE8, EMIT_TAPE8_V2,
    MODE_PACKED16, MODE_PACKED16_CL, MODE_PACKED32_CL, MODE_SPLIT16,
};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
pub const LIMIT: u32 = 16;

pub const WORD_SPLIT16: u8 = 0;
pub const WORD_PACKED16: u8 = 1;
pub const WORD_PACKED32: u8 = 2;

const LAZY_DENSITY: (usize, usize) = (3, 20);
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

/// Global route + peak-scratch counters (updated once per block, reset between runs in driver).
pub static STAT_OPEN_BLOCKS: AtomicUsize = AtomicUsize::new(0);
pub static STAT_FALLBACK_BLOCKS: AtomicUsize = AtomicUsize::new(0);
pub static STAT_PEAK_SCRATCH_BYTES: AtomicUsize = AtomicUsize::new(0);

pub fn reset_stats() {
    STAT_OPEN_BLOCKS.store(0, Ordering::Relaxed);
    STAT_FALLBACK_BLOCKS.store(0, Ordering::Relaxed);
    STAT_PEAK_SCRATCH_BYTES.store(0, Ordering::Relaxed);
}

pub fn read_stats() -> (usize, usize, usize) {
    (
        STAT_OPEN_BLOCKS.load(Ordering::Relaxed),
        STAT_FALLBACK_BLOCKS.load(Ordering::Relaxed),
        STAT_PEAK_SCRATCH_BYTES.load(Ordering::Relaxed),
    )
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
pub(super) struct Strip {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
}

impl Strip {
    #[inline(always)]
    pub(super) fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Band(u64);

impl Band {
    #[inline(always)]
    pub(super) fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    pub(super) fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub(super) fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub(super) fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0u8; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

#[inline(always)]
pub fn long_word32<'a>(slot: &[u8; 32], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

pub fn repeat(n: usize, out: &mut Vec<u8>) {
    let period = out.len();
    if period == 0 || period >= n {
        return;
    }
    out.resize(n, 0);
    let mut filled = period;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

pub(super) fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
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

pub(super) fn begin_packed16(words: usize, inline16: &mut Vec<[u8; INLINE]>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v[15] = 1;
            v
        }));
    }
    inline16.truncate(256);
    inline16.reserve_exact(words);
}

pub(super) fn begin_packed32(words: usize, words32: &mut Vec<[u8; 32]>) {
    if words32.len() < 256 {
        words32.clear();
        words32.extend((0..=255u8).map(|c| {
            let mut v = [0u8; 32];
            v[0] = c;
            v[31] = 1;
            v
        }));
    }
    words32.truncate(256);
    words32.reserve_exact(words);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

#[inline(always)]
fn lazy_counts_admit(records: usize, n: usize) -> bool {
    records * LAZY_DENSITY.1 < n * LAZY_DENSITY.0 && records * 64 >= n
}

#[inline(always)]
pub fn open_cells_cap(records: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || p as usize >= n {
        None
    } else if lazy_counts_admit(records, n) {
        if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
            Some(Cap::NONE)
        } else {
            Some(Cap::dense(n))
        }
    } else if records * 64 >= n && records * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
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

fn maximal(records: &[u16], mut visit: impl FnMut(u8, u32, u32)) {
    let mut pos = 0;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        visit(c, pos, width);
        pos += width;
    }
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

#[derive(Clone, Copy)]
struct First {
    thick_rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    m: u32,
    mark: u32,
    runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            runs: 0,
        }
    }
}

struct Pass<'a> {
    queues: outq::Queues<'a>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    f: First,
}

impl Pass<'_> {
    #[inline(always)]
    fn take(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        self.f.runs += 1;
        if width <= limit {
            self.piece(c, pos, width, true, p);
            return;
        }
        if p.wrapping_sub(pos) >= width {
            self.piece(c, pos, width, false, p);
        } else {
            self.take_marked(c, pos, width, p, limit);
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        split(c, pos, width, p, limit, |c, x, w, keep| {
            self.piece(c, x, w, keep, p)
        });
    }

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
}

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges(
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
        let mut queue = outq::Reader::new(out, spill, heads, a);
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

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    spill: outq::Spill,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    words32: Vec<[u8; 32]>,
    arenas: EmitterArenas,
}

impl Kernel {
    pub fn scratch_bytes(&self) -> usize {
        self.endpoint.scratch_bytes()
            + self.spill.scratch()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.words32.capacity() * 32
            + self.arenas.scratch_bytes()
    }

    #[inline(never)]
    fn pass1(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> Option<(First, usize, outq::Heads)> {
        let mut pass = Pass {
            queues: outq::Queues::new(out, &mut self.spill, cap.m),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            pass.take(c, pos, width, p, LIMIT)
        });
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        Some((f, ns, heads))
    }

    pub fn try_run<const EMITTER: u8, const WORD_MODE: u8>(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> bool {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        // Reserve `n + 32` for both `OutQ16` queues and 32B-overwriting emitters (`W3`/`E2`).
        out.resize(n + 32, 0);
        let Some((f, ns, heads)) = self.pass1(records, p, cap, out) else {
            return false;
        };

        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            runs,
        } = f;
        let mut stats = Counts {
            n,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n as u32);
        let first = starts(all);
        let mut write = starts(thick);

        let need = self.arena_words(ns, m as usize);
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
                let a = usize::from((sw[2] & 0xFF) as u8);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }

        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 && self.spelling.capacity() < 48 * 1024 {
            self.spelling
                .reserve_exact(48 * 1024 - self.spelling.capacity());
        }

        let cursors = match WORD_MODE {
            MODE_SPLIT16 => self.induced::<WORD_SPLIT16>(ns, n as u32, &thin, &mut stats),
            MODE_PACKED16 | MODE_PACKED16_CL => {
                self.induced::<WORD_PACKED16>(ns, n as u32, &thin, &mut stats)
            }
            MODE_PACKED32_CL => self.induced::<WORD_PACKED32>(ns, n as u32, &thin, &mut stats),
            _ => unreachable!(),
        };

        // Pad `spelling` by +32 zero bytes once/block for zero-memcpy 32B-chunk LONG modes.
        if WORD_MODE == MODE_PACKED16_CL || WORD_MODE == MODE_PACKED32_CL {
            self.spelling.resize(self.spelling.len() + 32, 0);
        }

        let word_count = if WORD_MODE == MODE_PACKED32_CL {
            self.words32.len()
        } else {
            self.inline16.len()
        };
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = word_count - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        wire_fwd_edges(
            out,
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges[..m as usize],
            &mut self.extra,
        );

        let words = WordsView {
            inline16: &self.inline16,
            lens: &self.lens,
            words32: &self.words32,
            spelling: &self.spelling,
        };

        if fits_emitter(EMITTER, wide, word_count, m, bits) {
            match EMITTER {
                EMIT_COUPLED4 => walk_coupled4::<WORD_MODE>(
                    &mut self.edges[..m as usize],
                    words,
                    n,
                    mark,
                    bits,
                    &mut self.arenas.coupled,
                    out,
                ),
                EMIT_CHUNK8 => walk_chunk8::<WORD_MODE>(
                    &mut self.edges[..m as usize],
                    words,
                    n,
                    mark,
                    bits,
                    &mut self.arenas.chunk,
                    out,
                ),
                EMIT_TAPE8 => walk_tape8::<WORD_MODE>(
                    &mut self.edges[..m as usize],
                    words,
                    n,
                    mark,
                    bits,
                    &mut self.arenas.tape,
                    out,
                ),
                EMIT_TAPE8_V2 => walk_tape8_v2::<WORD_MODE>(
                    &mut self.edges[..m as usize],
                    words,
                    n,
                    mark,
                    bits,
                    &mut self.arenas.tape,
                    out,
                ),
                _ => unreachable!(),
            }
        } else {
            emit_fallback::<WORD_MODE>(
                &self.edges[..m as usize],
                &self.extra,
                words,
                n,
                mark,
                bits,
                out,
            );
        }

        let sb = self.scratch_bytes();
        STAT_PEAK_SCRATCH_BYTES.fetch_max(sb, Ordering::Relaxed);
        true
    }
}

/// Drop-in `mibz2::bwt::InverseBwt` adapter with 100% exact shipped `OpenCells` admission
/// (`open_cells_cap` + `within_cap` + `invert_in_place` forwarding to `Segmented`).
#[derive(Default)]
pub struct FactorCells<const EMITTER: u8, const WORD_MODE: u8> {
    pub kernel: Kernel,
    pub fallback: Segmented,
}

impl<const EMITTER: u8, const WORD_MODE: u8> InverseBwt for FactorCells<EMITTER, WORD_MODE> {
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        let recs = r.records();
        if let Some(cap) = open_cells_cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, p, LIMIT, cap)
            {
                STAT_FALLBACK_BLOCKS.fetch_add(1, Ordering::Relaxed);
                return self.fallback.invert_runs(r, n, p, out, k);
            }
            if self.kernel.try_run::<EMITTER, WORD_MODE>(recs, n, p, cap, out) {
                STAT_OPEN_BLOCKS.fetch_add(1, Ordering::Relaxed);
                return true;
            }
        }
        STAT_FALLBACK_BLOCKS.fetch_add(1, Ordering::Relaxed);
        self.fallback.invert_runs(r, n, p, out, k)
    }

    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        STAT_FALLBACK_BLOCKS.fetch_add(1, Ordering::Relaxed);
        self.fallback.invert(ll, counts, orig_ptr, out);
    }

    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {
        STAT_FALLBACK_BLOCKS.fetch_add(1, Ordering::Relaxed);
        self.fallback.invert_in_place(ll, counts, orig_ptr)
    }

    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        checkpoints: &[[u32; 256]],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        STAT_FALLBACK_BLOCKS.fetch_add(1, Ordering::Relaxed);
        self.fallback
            .invert_checkpointed(ll, counts, checkpoints, orig_ptr, out);
    }
}

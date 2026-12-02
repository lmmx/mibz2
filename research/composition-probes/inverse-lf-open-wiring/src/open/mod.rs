#![forbid(unsafe_code)]
#![allow(dead_code)]

//! Standalone OpenCells probe comparing:
//! - `C1_matched_fwd`: verbatim forward `OpenCells` (`OutQ16` + `Endpoint` + `wire_fwd_edges` +
//!   4-lane forward `lanes::walk`), and
//! - `InvKernel` (`V1a`, `V1b`, `V1c`, `V2`, `V3`): exact inverse-order `LF` Open wiring
//!   (`edges_bwd[j] = (code(pi_ret(j)) << bits) | Phi(pi_ret(j))`) eliminating `OutQ16`, `Spill`,
//!   and `out.resize(n + INLINE, 0)` via a single sequential write pass over `edges[0..m]` with a
//!   2 KiB L1d `ActiveBand[256]`, paired with right-aligned 4-lane backward bounded-slab emission
//!   (`bwd_lanes::walk_bwd`).

mod bwd_lanes;
mod endpoint;
mod lanes;
#[allow(clippy::chunks_exact_to_as_chunks, clippy::manual_is_multiple_of)]
mod outq;

use mibz2::block::Symbols;
use mibz2::ErrorKind;

pub const INLINE: usize = 16;
pub const LONG: u8 = INLINE as u8 + 1;

#[derive(Default, Clone, Copy, Debug)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireMode {
    /// Re-read `records: &[u16]` directly during `wire_bwd` (0 B extra scratch).
    Reread,
    /// Emit compact maximal-merged `thin_runs: Vec<u16>` during Pass 1; fast `w == 1` branch.
    ThinBufBranch,
    /// Emit compact maximal-merged `thin_runs: Vec<u16>` during Pass 1; packed u64 ActiveBand +
    /// register `j` + 4-wide sequential store for `w <= 4`.
    ThinBufVec4,
    /// Emit compact maximal-merged `thin_runs: Vec<u16>` during Pass 1; packed u64 ActiveBand +
    /// register `j` + unconditional 8-wide sequential store (`w <= 8`, ~98% branchless).
    ThinBufUncond8,
}

#[derive(Clone, Copy)]
pub(super) struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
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

/// 2 KiB L1d-resident per-byte active band cursor for sequential inverse-LF wiring.
#[derive(Clone, Copy, Default)]
struct ActiveBand {
    /// Remaining retained rows in the current band for byte `a`.
    rem: u32,
    /// Packed next edge value: `(code << bits) | dst_cur`.
    val: u32,
}

#[derive(Clone, Copy)]
struct First {
    thick_rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    m: u32,
    mark: u32,
    mark_byte: u8,
    runs: usize,
}

impl Default for First {
    fn default() -> Self {
        Self {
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
    bwd_lanes: bwd_lanes::BwdArena,
    thin_runs: Vec<u16>,
}

impl Kernel {
    /// Persistent scratch capacity (in bytes) currently allocated by this kernel instance.
    pub fn allocated_bytes(&self, is_bwd: bool) -> usize {
        let base = self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.thin_runs.capacity() * 2;
        if is_bwd {
            base + self.bwd_lanes.bytes_allocated()
        } else {
            // Forward kernel holds `lanes` (<= 80 KiB) + `spill` (a few KiB); expose arena upper bound.
            base + 80 * 1024
        }
    }

    /// Clear `thin_runs` capacity when switching between arms so peak-memory accounting is exact.
    pub fn reset_scratch(&mut self) {
        self.thin_runs = Vec::new();
    }
}

#[inline(always)]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut out = [0u32; 256];
    let mut sum = 0u32;
    for i in 0..256 {
        out[i] = sum;
        sum += counts[i];
    }
    out
}

#[inline(always)]
pub(super) fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0u8; INLINE];
    slot[0..4].copy_from_slice(&start.to_ne_bytes());
    slot[4..8].copy_from_slice(&(end - start).to_ne_bytes());
    slot
}

#[inline(always)]
pub(super) fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_ne_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let len = u32::from_ne_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..start + len]
}

pub(super) fn begin_inline(extra: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    let cap = 256 + extra;
    if inline16.capacity() < cap {
        inline16.reserve(cap - inline16.len());
    }
    if lens.capacity() < cap {
        lens.reserve(cap - lens.len());
    }
    for b in 0..=255u8 {
        let mut slot = [0u8; INLINE];
        slot[0] = b;
        inline16.push(slot);
        lens.push(1);
    }
}

#[inline(always)]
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

// ---------------------------------------------------------------------------
// C1_matched_fwd: verbatim forward OpenCells (OutQ16 + Endpoint + wire_fwd + lanes)
// ---------------------------------------------------------------------------

struct FwdPass<'a> {
    queues: outq::Queues<'a>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    f: First,
}

impl FwdPass<'_> {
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
        let need = (at + 3).max(2 * self.edges.len()).max(1024);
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
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }
}

impl Kernel {
    #[inline(never)]
    fn phase_fwd_pass1(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (First, usize, outq::Heads) {
        out.resize(n as usize + INLINE, 0);
        let mut pass = FwdPass {
            queues: outq::Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            pass.take(c, pos, width, p, limit);
        });
        let ns = pass.ns;
        let heads = pass.queues.heads();
        (pass.f, ns, heads)
    }

    #[inline(never)]
    fn phase_induced(&mut self, f: &First, ns: usize, n: u32) -> (Counts, [usize; 256]) {
        let First {
            thick_rows,
            thin,
            thick,
            m,
            runs,
            ..
        } = *f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);
        let need = self.arena_words(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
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
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let cursors = self.induced(ns, n, &thin, &mut stats);
        stats.bands = self.bands.len();
        (stats, cursors)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn phase_fwd_wire(
        &mut self,
        f: &First,
        cursors: &[usize; 256],
        out: &[u8],
        heads: &outq::Heads,
    ) -> (u32, bool) {
        let m = f.m;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        self.predecessor = None;
        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if !wide && m >= 65_536 && xor {
            self.predecessor = Some(wire_xor_edges(
                out,
                &self.spill,
                heads,
                &self.bands,
                cursors,
                m as usize,
                f.mark,
                f.mark_byte,
                bits,
                &mut self.edges,
            ));
        } else {
            wire_fwd_edges(
                out,
                &self.spill,
                heads,
                &self.bands,
                cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }
        (bits, wide)
    }

    #[inline(never)]
    fn phase_fwd_walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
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

    /// Matched forward control `C1_matched_fwd`.
    pub fn run_fwd(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> Counts {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (f, ns, heads) = self.phase_fwd_pass1(records, n as u32, p, limit, out);
        let (mut stats, cursors) = self.phase_induced(&f, ns, n as u32);
        let (bits, _wide) = self.phase_fwd_wire(&f, &cursors, out, &heads);
        stats.table_bytes = 4 * (f.m as usize + self.extra.len());
        self.phase_fwd_walk(n, f.m as usize, f.mark, bits, out);
        stats
    }

    // -----------------------------------------------------------------------
    // Inverse-order (LF) Open wiring + right-aligned backward 4-lane walk
    // -----------------------------------------------------------------------

    #[cold]
    #[inline(never)]
    fn grow_edges_count(edges: &mut Vec<u32>, at: usize) {
        let need = (at + 3).max(2 * edges.len()).max(1024);
        edges.reserve_exact(need - edges.len());
        edges.resize(need, 0);
    }

    #[inline(never)]
    fn phase_bwd_pass1_count(
        &mut self,
        records: &[u16],
        p: u32,
        limit: u32,
        save_thin: bool,
    ) -> (First, usize) {
        let mut f = First::default();
        let mut ns = 0usize;
        let rlen = records.len();
        if save_thin {
            if self.thin_runs.len() < rlen {
                self.thin_runs.resize(rlen, 0);
            }
        } else {
            self.thin_runs.clear();
        }
        let edges = &mut self.edges;
        let thin_slice: &mut [u16] = if save_thin {
            &mut self.thin_runs[..rlen]
        } else {
            &mut []
        };
        let mut nt = 0usize;
        let mut pos = 0u32;
        let mut m = 0u32;
        let mut runs = 0usize;
        if rlen > 0 {
            let mut cur = records[0];
            let mut i = 1usize;
            loop {
                let c = (cur >> 8) as u8;
                let mut width = u32::from(cur & 255);
                let mut done = true;
                while i < rlen {
                    let nxt = records[i];
                    i += 1;
                    if (nxt >> 8) as u8 != c {
                        cur = nxt;
                        done = false;
                        break;
                    }
                    width += u32::from(nxt & 255);
                }
                runs += 1;
                if width <= limit {
                    let a = usize::from(c);
                    if p.wrapping_sub(pos) < width {
                        f.mark = m + (p - pos);
                        f.mark_byte = c;
                    }
                    if save_thin && nt < thin_slice.len() {
                        thin_slice[nt] = ((c as u16) << 8) | (width as u16);
                        nt += 1;
                    }
                    f.thin[a] += width;
                    m += width;
                } else if p.wrapping_sub(pos) >= width {
                    let a = usize::from(c);
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        Self::grow_edges_count(edges, at);
                    }
                    edges[at..at + 3].copy_from_slice(&[
                        pos,
                        f.thin[a] + f.thick_rows[a],
                        (width << 8) | u32::from(c),
                    ]);
                    ns += 1;
                    f.thick[a] += 1;
                    f.thick_rows[a] += width;
                } else {
                    split(c, pos, width, p, limit, |c2, x, w, keep| {
                        let a = usize::from(c2);
                        if keep {
                            if p.wrapping_sub(x) < w {
                                f.mark = m + (p - x);
                                f.mark_byte = c2;
                            }
                            if save_thin && nt < thin_slice.len() {
                                thin_slice[nt] = ((c2 as u16) << 8) | (w as u16);
                                nt += 1;
                            }
                            f.thin[a] += w;
                            m += w;
                        } else {
                            let at = 3 * ns;
                            if edges.len() < at + 3 {
                                Self::grow_edges_count(edges, at);
                            }
                            edges[at..at + 3].copy_from_slice(&[
                                x,
                                f.thin[a] + f.thick_rows[a],
                                (w << 8) | u32::from(c2),
                            ]);
                            ns += 1;
                            f.thick[a] += 1;
                            f.thick_rows[a] += w;
                        }
                    });
                }
                pos += width;
                if done {
                    break;
                }
            }
        }
        if save_thin {
            self.thin_runs.truncate(nt);
        }
        f.m = m;
        f.runs = runs;
        (f, ns)
    }

    /// Fused safe MTF/RLE2 -> Pass1_count + compact `thin_runs: Vec<u16>` (`V3_inv_fused_mtf`).
    /// Preserves exact `runs::front_scalar` semantics (RUNA/RUNB weight, `MAX_RUN_WEIGHT`,
    /// `n <= max_len`, non-injective `seq_to_unseq` merging).
    #[inline(never)]
    fn phase_bwd_pass1_fused_mtf(
        &mut self,
        b: &Symbols,
        limit: u32,
    ) -> Result<(First, usize, usize), ErrorKind> {
        const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;
        let syms = &b.syms;
        let max_len = b.max_len;
        let p = b.orig_ptr;
        let mut mtf = b.seq_to_unseq;
        let mut f = First::default();
        let mut ns = 0usize;
        self.thin_runs.clear();
        let est_thin = syms.len().min(max_len);
        if self.thin_runs.capacity() < est_thin {
            self.thin_runs.reserve(est_thin - self.thin_runs.len());
        }

        let mut pos = 0u32;
        let mut open_c = 0u8;
        let mut open_w = 0u32;
        let mut power = 1u32;
        let mut run = 0u32;

        let edges = &mut self.edges;
        let thin_runs = &mut self.thin_runs;

        let mut emit_maximal = |c: u8, w: u32, pos: &mut u32| {
            let x = *pos;
            f.runs += 1;
            if w <= limit {
                let a = usize::from(c);
                if p.wrapping_sub(x) < w {
                    f.mark = f.m + (p - x);
                    f.mark_byte = c;
                }
                thin_runs.push(((c as u16) << 8) | (w as u16));
                f.thin[a] += w;
                f.m += w;
            } else if p.wrapping_sub(x) >= w {
                let a = usize::from(c);
                let at = 3 * ns;
                if edges.len() < at + 3 {
                    Self::grow_edges_count(edges, at);
                }
                edges[at..at + 3].copy_from_slice(&[
                    x,
                    f.thin[a] + f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
                ns += 1;
                f.thick[a] += 1;
                f.thick_rows[a] += w;
            } else {
                split(c, x, w, p, limit, |c2, sx, sw, keep| {
                    let a = usize::from(c2);
                    if keep {
                        if p.wrapping_sub(sx) < sw {
                            f.mark = f.m + (p - sx);
                            f.mark_byte = c2;
                        }
                        thin_runs.push(((c2 as u16) << 8) | (sw as u16));
                        f.thin[a] += sw;
                        f.m += sw;
                    } else {
                        let at = 3 * ns;
                        if edges.len() < at + 3 {
                            Self::grow_edges_count(edges, at);
                        }
                        edges[at..at + 3].copy_from_slice(&[
                            sx,
                            f.thin[a] + f.thick_rows[a],
                            (sw << 8) | u32::from(c2),
                        ]);
                        ns += 1;
                        f.thick[a] += 1;
                        f.thick_rows[a] += sw;
                    }
                });
            }
            *pos = x + w;
        };

        let mut total_n = 0usize;
        for &s in syms {
            if s <= 1 {
                if power >= MAX_RUN_WEIGHT {
                    return Err(ErrorKind::RunTooLong);
                }
                run += (u32::from(s) + 1) * power;
                power <<= 1;
            } else {
                if run > 0 {
                    let c0 = mtf[0];
                    total_n += run as usize;
                    if total_n > max_len {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    if open_w == 0 {
                        open_c = c0;
                        open_w = run;
                    } else if open_c == c0 {
                        open_w += run;
                    } else {
                        emit_maximal(open_c, open_w, &mut pos);
                        open_c = c0;
                        open_w = run;
                    }
                    run = 0;
                    power = 1;
                }
                if s == b.eob {
                    break;
                }
                let idx = (s - 1).min(255) as usize;
                let c = mtf[idx];
                // Fast MTF move-to-front in safe Rust (small idx common).
                if idx == 1 {
                    mtf[1] = mtf[0];
                    mtf[0] = c;
                } else {
                    mtf.copy_within(0..idx, 1);
                    mtf[0] = c;
                }
                total_n += 1;
                if total_n > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                if open_w == 0 {
                    open_c = c;
                    open_w = 1;
                } else if open_c == c {
                    open_w += 1;
                } else {
                    emit_maximal(open_c, open_w, &mut pos);
                    open_c = c;
                    open_w = 1;
                }
            }
        }
        if run > 0 {
            let c0 = mtf[0];
            total_n += run as usize;
            if total_n > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            if open_w == 0 {
                open_c = c0;
                open_w = run;
            } else if open_c == c0 {
                open_w += run;
            } else {
                emit_maximal(open_c, open_w, &mut pos);
                open_c = c0;
                open_w = run;
            }
        }
        if open_w > 0 {
            emit_maximal(open_c, open_w, &mut pos);
        }
        if total_n == 0 || (p as usize) >= total_n {
            return Err(ErrorKind::BadOrigPtr);
        }
        Ok((f, ns, total_n))
    }

    #[inline(never)]
    fn phase_right_align_inline16(&mut self) {
        for (slot, &len) in self.inline16.iter_mut().zip(&self.lens) {
            if len != LONG {
                let shift = 8 * (INLINE - usize::from(len));
                let w = u128::from_le_bytes(*slot);
                *slot = (w << shift).to_le_bytes();
            }
        }
    }

    #[inline(never)]
    fn phase_bwd_wire(
        &mut self,
        f: &First,
        cursors: &[usize; 256],
        records: &[u16],
        p: u32,
        limit: u32,
        mode: WireMode,
    ) -> (u32, bool) {
        let m = f.m;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        let slack = match mode {
            WireMode::ThinBufVec4 => 4,
            WireMode::ThinBufUncond8 => 8,
            _ => 0,
        };
        let need_edges = m as usize + slack;
        if self.edges.len() < need_edges {
            self.edges.resize(need_edges, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
            wire_bwd_wide(
                &self.bands,
                cursors,
                &self.thin_runs,
                records,
                p,
                limit,
                mode == WireMode::Reread,
                &mut self.edges[..m as usize],
                &mut self.extra,
            );
            return (bits, true);
        }
        match mode {
            WireMode::Reread => {
                wire_bwd_reread_narrow(
                    &self.bands,
                    cursors,
                    records,
                    p,
                    limit,
                    bits,
                    &mut self.edges[..m as usize],
                );
            }
            WireMode::ThinBufBranch => {
                wire_bwd_thinbuf_branch_narrow(
                    &self.bands,
                    cursors,
                    &self.thin_runs,
                    bits,
                    &mut self.edges[..m as usize],
                );
            }
            WireMode::ThinBufVec4 => {
                wire_bwd_thinbuf_vec4_narrow(
                    &self.bands,
                    cursors,
                    &self.thin_runs,
                    bits,
                    &mut self.edges[..need_edges],
                );
            }
            WireMode::ThinBufUncond8 => {
                wire_bwd_thinbuf_uncond8_narrow(
                    &self.bands,
                    cursors,
                    &self.thin_runs,
                    bits,
                    &mut self.edges[..need_edges],
                );
            }
        }
        (bits, false)
    }

    #[inline(never)]
    fn phase_bwd_walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = bwd_lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            bwd_lanes::walk_bwd(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.bwd_lanes,
                out,
            );
        } else {
            emit_bwd(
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

    /// Run exact inverse-order `LF` Open decoding from prebuilt `records: &[u16]`.
    pub fn run_inv(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        mode: WireMode,
        out: &mut Vec<u8>,
    ) -> Counts {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let save_thin = mode != WireMode::Reread;
        let (f, ns) = self.phase_bwd_pass1_count(records, p, limit, save_thin);
        let (mut stats, cursors) = self.phase_induced(&f, ns, n as u32);
        self.phase_right_align_inline16();
        let (bits, _wide) = self.phase_bwd_wire(&f, &cursors, records, p, limit, mode);
        stats.table_bytes = 4 * (f.m as usize + self.extra.len());
        self.phase_bwd_walk(n, f.m as usize, f.mark, bits, out);
        stats
    }

    /// Phased timing helper for `C1_matched_fwd` (returns `[pass1, induced, align, wire, walk]` ns).
    pub fn run_fwd_phased(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> [u64; 5] {
        use std::time::Instant;
        let t0 = Instant::now();
        let (f, ns, heads) = self.phase_fwd_pass1(records, n as u32, p, limit, out);
        let t1 = Instant::now();
        let (_stats, cursors) = self.phase_induced(&f, ns, n as u32);
        let t2 = Instant::now();
        let (bits, _wide) = self.phase_fwd_wire(&f, &cursors, out, &heads);
        let t3 = Instant::now();
        self.phase_fwd_walk(n, f.m as usize, f.mark, bits, out);
        let t4 = Instant::now();
        [
            (t1 - t0).as_nanos() as u64,
            (t2 - t1).as_nanos() as u64,
            0,
            (t3 - t2).as_nanos() as u64,
            (t4 - t3).as_nanos() as u64,
        ]
    }

    /// Phased timing helper for `InvKernel` (returns `[pass1, induced, align, wire, walk]` ns).
    pub fn run_inv_phased(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        mode: WireMode,
        out: &mut Vec<u8>,
    ) -> [u64; 5] {
        use std::time::Instant;
        let save_thin = mode != WireMode::Reread;
        let t0 = Instant::now();
        let (f, ns) = self.phase_bwd_pass1_count(records, p, limit, save_thin);
        let t1 = Instant::now();
        let (_stats, cursors) = self.phase_induced(&f, ns, n as u32);
        let t2 = Instant::now();
        self.phase_right_align_inline16();
        let t3 = Instant::now();
        let (bits, _wide) = self.phase_bwd_wire(&f, &cursors, records, p, limit, mode);
        let t4 = Instant::now();
        self.phase_bwd_walk(n, f.m as usize, f.mark, bits, out);
        let t5 = Instant::now();
        [
            (t1 - t0).as_nanos() as u64,
            (t2 - t1).as_nanos() as u64,
            (t3 - t2).as_nanos() as u64,
            (t4 - t3).as_nanos() as u64,
            (t5 - t4).as_nanos() as u64,
        ]
    }

    /// Run cross-stage fused `MTF/RLE2 -> Pass1_count + thin_runs -> Induced -> Wire_bwd -> Walk_bwd`
    /// directly from `block::Symbols` (`V3_inv_fused_mtf`).
    pub fn run_inv_fused_mtf(
        &mut self,
        b: &Symbols,
        limit: u32,
        mode: WireMode,
        out: &mut Vec<u8>,
    ) -> Result<(Counts, usize), ErrorKind> {
        let wire_mode = if mode == WireMode::Reread {
            WireMode::ThinBufBranch
        } else {
            mode
        };
        let (f, ns, n) = self.phase_bwd_pass1_fused_mtf(b, limit)?;
        let (mut stats, cursors) = self.phase_induced(&f, ns, n as u32);
        self.phase_right_align_inline16();
        let (bits, _wide) = self.phase_bwd_wire(&f, &cursors, &[], b.orig_ptr, limit, wire_mode);
        stats.table_bytes = 4 * (f.m as usize + self.extra.len());
        self.phase_bwd_walk(n, f.m as usize, f.mark, bits, out);
        Ok((stats, n))
    }
}

// ---------------------------------------------------------------------------
// Inverse-LF sequential wiring kernels (zero OutQ16, 2 KiB L1d ActiveBand)
// ---------------------------------------------------------------------------

#[inline(always)]
fn init_active_bands_u64(
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
) -> ([u64; 256], [u32; 256]) {
    let mut active = [0u64; 256];
    let mut cur_idx = [0u32; 256];
    let nb = bands.len();
    for a in 0..256 {
        let ci = cursors[a];
        let end_ci = cursors.get(a + 1).copied().unwrap_or(nb);
        cur_idx[a] = ci as u32;
        if ci < end_ci {
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            let rem = b.end() - bstart;
            let val = (b.code() << bits) | b.dst();
            active[a] = (u64::from(rem) << 32) | u64::from(val);
        }
    }
    (active, cur_idx)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_bwd_cross_band_u64(
    bands: &[Band],
    active: &mut [u64; 256],
    cur_idx: &mut [u32; 256],
    a: usize,
    mut left: u32,
    bits: u32,
    edges: &mut [u32],
    mut j: usize,
) -> usize {
    let mut slot = active[a];
    while left > 0 {
        let mut rem = (slot >> 32) as u32;
        let mut val = slot as u32;
        if rem == 0 {
            let next_ci = cur_idx[a] as usize + 1;
            cur_idx[a] = next_ci as u32;
            let b = bands[next_ci];
            let bstart = bands[next_ci - 1].end();
            rem = b.end() - bstart;
            val = (b.code() << bits) | b.dst();
        }
        let span = left.min(rem);
        let mut v = val;
        for e in &mut edges[j..j + span as usize] {
            *e = v;
            v = v.wrapping_add(1);
        }
        j += span as usize;
        rem -= span;
        slot = (u64::from(rem) << 32) | u64::from(v);
        left -= span;
    }
    active[a] = slot;
    j
}

#[cold]
#[inline(never)]
fn wire_bwd_tail_gt(edges: &mut [u32], j: usize, mut v: u32, w: usize) {
    for e in &mut edges[j..j + w] {
        *e = v;
        v = v.wrapping_add(1);
    }
}

#[inline(never)]
fn wire_bwd_thinbuf_branch_narrow(
    bands: &[Band],
    cursors: &[usize; 256],
    thin_runs: &[u16],
    bits: u32,
    edges: &mut [u32],
) {
    let (mut active, mut cur_idx) = init_active_bands_u64(bands, cursors, bits);
    let mut j = 0usize;
    for &rec in thin_runs {
        let a = usize::from((rec >> 8) as u8);
        let w = u32::from(rec & 0xFF);
        let slot = active[a];
        let rem = (slot >> 32) as u32;
        if w <= rem {
            let v = slot as u32;
            active[a] = (u64::from(rem - w) << 32) | u64::from(v.wrapping_add(w));
            if w == 1 {
                edges[j] = v;
                j += 1;
            } else {
                let mut cur = v;
                let end = j + w as usize;
                for e in &mut edges[j..end] {
                    *e = cur;
                    cur = cur.wrapping_add(1);
                }
                j = end;
            }
        } else {
            j = wire_bwd_cross_band_u64(bands, &mut active, &mut cur_idx, a, w, bits, edges, j);
        }
    }
    debug_assert_eq!(j, edges.len());
}

#[inline(never)]
fn wire_bwd_thinbuf_vec4_narrow(
    bands: &[Band],
    cursors: &[usize; 256],
    thin_runs: &[u16],
    bits: u32,
    edges: &mut [u32],
) {
    let (mut active, mut cur_idx) = init_active_bands_u64(bands, cursors, bits);
    let mut j = 0usize;
    let m = edges.len() - 4;
    for &rec in thin_runs {
        let a = usize::from((rec >> 8) as u8);
        let w = u32::from(rec & 0xFF);
        let slot = active[a];
        let rem = (slot >> 32) as u32;
        if w <= rem {
            let v = slot as u32;
            active[a] = (u64::from(rem - w) << 32) | u64::from(v.wrapping_add(w));
            if w <= 4 && j <= m {
                edges[j..j + 4].copy_from_slice(&[
                    v,
                    v.wrapping_add(1),
                    v.wrapping_add(2),
                    v.wrapping_add(3),
                ]);
                j += w as usize;
            } else {
                wire_bwd_tail_gt(edges, j, v, w as usize);
                j += w as usize;
            }
        } else {
            j = wire_bwd_cross_band_u64(bands, &mut active, &mut cur_idx, a, w, bits, edges, j);
        }
    }
}

#[inline(never)]
fn wire_bwd_thinbuf_uncond8_narrow(
    bands: &[Band],
    cursors: &[usize; 256],
    thin_runs: &[u16],
    bits: u32,
    edges: &mut [u32],
) {
    let (mut active, mut cur_idx) = init_active_bands_u64(bands, cursors, bits);
    let mut j = 0usize;
    let m = edges.len() - 8;
    for &rec in thin_runs {
        let a = usize::from((rec >> 8) as u8);
        let w = u32::from(rec & 0xFF);
        let slot = active[a];
        let rem = (slot >> 32) as u32;
        if w <= rem {
            let v = slot as u32;
            active[a] = (u64::from(rem - w) << 32) | u64::from(v.wrapping_add(w));
            if w <= 8 && j <= m {
                edges[j..j + 8].copy_from_slice(&[
                    v,
                    v.wrapping_add(1),
                    v.wrapping_add(2),
                    v.wrapping_add(3),
                    v.wrapping_add(4),
                    v.wrapping_add(5),
                    v.wrapping_add(6),
                    v.wrapping_add(7),
                ]);
                j += w as usize;
            } else {
                wire_bwd_tail_gt(edges, j, v, w as usize);
                j += w as usize;
            }
        } else {
            j = wire_bwd_cross_band_u64(bands, &mut active, &mut cur_idx, a, w, bits, edges, j);
        }
    }
}

#[inline(never)]
fn wire_bwd_reread_narrow(
    bands: &[Band],
    cursors: &[usize; 256],
    records: &[u16],
    p: u32,
    limit: u32,
    bits: u32,
    edges: &mut [u32],
) {
    let (mut active, mut cur_idx) = init_active_bands_u64(bands, cursors, bits);
    let mut j = 0usize;
    let mut pos = 0u32;
    let rlen = records.len();
    if rlen > 0 {
        let mut cur = records[0];
        let mut i = 1usize;
        loop {
            let c = (cur >> 8) as u8;
            let mut width = u32::from(cur & 255);
            let mut done = true;
            while i < rlen {
                let nxt = records[i];
                i += 1;
                if (nxt >> 8) as u8 != c {
                    cur = nxt;
                    done = false;
                    break;
                }
                width += u32::from(nxt & 255);
            }
            if width <= limit {
                let a = usize::from(c);
                let slot = active[a];
                let rem = (slot >> 32) as u32;
                if width <= rem {
                    let v = slot as u32;
                    active[a] = (u64::from(rem - width) << 32) | u64::from(v.wrapping_add(width));
                    if width == 1 {
                        edges[j] = v;
                        j += 1;
                    } else {
                        let mut cv = v;
                        let end = j + width as usize;
                        for e in &mut edges[j..end] {
                            *e = cv;
                            cv = cv.wrapping_add(1);
                        }
                        j = end;
                    }
                } else {
                    j = wire_bwd_cross_band_u64(
                        bands,
                        &mut active,
                        &mut cur_idx,
                        a,
                        width,
                        bits,
                        edges,
                        j,
                    );
                }
            } else if p.wrapping_sub(pos) < width {
                let a = usize::from(c);
                j = wire_bwd_cross_band_u64(bands, &mut active, &mut cur_idx, a, 1, bits, edges, j);
            }
            pos += width;
            if done {
                break;
            }
        }
    }
    debug_assert_eq!(j, edges.len());
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_bwd_wide(
    bands: &[Band],
    cursors: &[usize; 256],
    thin_runs: &[u16],
    records: &[u16],
    p: u32,
    limit: u32,
    reread: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut cur = *cursors;
    let mut stream = [0u32; 256];
    let nb = bands.len();
    for a in 0..256 {
        let ci = cursors[a];
        if ci < cursors.get(a + 1).copied().unwrap_or(nb) {
            stream[a] = if ci == 0 { 0 } else { bands[ci - 1].end() };
        }
    }
    let mut j = 0usize;
    let mut emit_thin = |c: u8, w: u32| {
        let a = usize::from(c);
        let mut z = stream[a];
        let end = z + w;
        while z < end {
            let ci = cur[a];
            let b = bands[ci];
            let bend = b.end();
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            let span = (end.min(bend) - z) as usize;
            let dest = b.dst() + (z - bstart);
            let bcode = b.code();
            extra[j..j + span].fill(bcode);
            let mut v = dest;
            for e in &mut edges[j..j + span] {
                *e = v;
                v = v.wrapping_add(1);
            }
            j += span;
            z += span as u32;
            cur[a] += usize::from(z == bend);
        }
        stream[a] = end;
    };
    if reread {
        maximal(records, |c, pos, width| {
            split(c, pos, width, p, limit, |c2, _, w, keep| {
                if keep {
                    emit_thin(c2, w);
                }
            });
        });
    } else {
        for &rec in thin_runs {
            emit_thin((rec >> 8) as u8, u32::from(rec & 0xFF));
        }
    }
    debug_assert_eq!(j, edges.len());
}

// ---------------------------------------------------------------------------
// Forward wiring + fallback emit helpers (verbatim from src/open.rs)
// ---------------------------------------------------------------------------

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_edges(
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
        let mut queue = outq::XorReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out, spill, heads, a, cells, mark, mark_byte,
        );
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
        let mut queue =
            outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(out, spill, heads, a);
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

#[allow(clippy::too_many_arguments)]
pub(super) fn emit(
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
            let take = word.len().min(n.saturating_sub(at));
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

/// Single-lane backward fallback emission for `!bwd_lanes::fits` (small `m < 256`, `wide`, or
/// corrupt-input fallback). Writes right-to-left in exact forward byte order with zero reversal.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_bwd(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline_right: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = n + INLINE;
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
            let l = usize::from(len);
            if at >= INLINE && at - l >= INLINE {
                out[at - INLINE..at].copy_from_slice(&inline_right[code]);
                at -= l;
            } else {
                let avail = at.saturating_sub(INLINE);
                let take = l.min(avail);
                let word = &inline_right[code][INLINE - l..INLINE];
                out[at - take..at].copy_from_slice(&word[l - take..]);
                at -= take;
            }
        } else {
            let word = long_word(&inline_right[code], spelling);
            let avail = at.saturating_sub(INLINE);
            let take = word.len().min(avail);
            out[at - take..at].copy_from_slice(&word[word.len() - take..]);
            at -= take;
        }
        if j == mark || at <= INLINE {
            break;
        }
    }
    let written = (n + INLINE) - at;
    if written > 0 {
        out.copy_within(at..n + INLINE, 0);
    }
    out.truncate(written.min(n));
    repeat(n, out);
}

pub(super) fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

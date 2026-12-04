#![forbid(unsafe_code)]

//! Unified `#![forbid(unsafe_code)]` `InverseBwt` adapters for our controlled ablation and
//! composition ladder over `#2380` `OpenFwdSotaCells`:
//! - Exact `OpenCells` routing/adapter parity (`invert_in_place`, `within_cap`, `recs*64 >= n`),
//! - `V1_chunklong`: `inline16` + `lens` + zero-`memcpy` inline 32B-chunk `LONG`,
//! - `V2_packed32`: direct `PackedWord32` + zero-`memcpy` inline 32B-chunk `LONG`,
//! - `V3_cl_privoutq` / `V4_p32_privoutq`: lazy persistent worker-private `outq_buf` eliminating
//!   `900 KiB` `memset(0)` on every recycled Open block (`0 B` extra heap on non-Open workers).

use crate::endpoint_p32::{
    arena_words_p32, induced_aos6_packed32, INLINE32, SPELLING_PAD,
};
use crate::lanes_v3::{
    emit_fwd_p32, fits as fits_v3, walk_fwd_chunklong, walk_fwd_packed32, ArenaPadded,
};
use crate::outq_slot4::{self, Heads, QueuesOf, Spill, FOLD_CHUNK, FOLD_STRIDE};
use openlf_decoupled_overlaid::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch, INLINE,
};
use openlf_decoupled_overlaid::lanes_fwd_decoupled::{
    self, emit_fwd, walk_fwd_decoupled, ArenaFwd,
};
use openlf_decoupled_overlaid::open_lf::Cap;

const LIMIT: u32 = 16;
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const LAZY_DENSITY: (usize, usize) = (3, 20);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseBMode {
    /// Original `#2380` `inline16` + `lens` + `walk_fwd_decoupled` (`libc::memcpy` on `LONG`).
    Orig16,
    /// `V1`: `inline16` + `lens` + `+32 B` `spelling`/`SLAB` pad + inline 32B-chunk `LONG`.
    ChunkLong16,
    /// `V2`: direct `PackedWord32` (`[u8; 32]`, no `lens`) + inline 32B-chunk `LONG`.
    Packed32ChunkLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowDensityGate {
    /// Buggy `#2380` behavior: admits all `r/n < 0.10` including `r/n < 1/64`.
    AdmitAll,
    /// Exact shipped `OpenCells` behavior: refuses `r/n < 1/64` (routes to `Segmented`).
    ShippedFloor,
    /// Experimental `R2`: refuses tiny-record `runs` (`r/n < 1/64 && recs < min_recs`), admits
    /// structured `pattern` (`r/n < 1/64 && recs >= min_recs`) to Open.
    MinRecsFloor(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelConfig {
    pub delegate_in_place: bool,
    pub pre_within_cap: bool,
    pub low_density: LowDensityGate,
    pub phase_b: PhaseBMode,
    pub priv_outq: bool,
}

impl KernelConfig {
    pub const A1_INPLACE: Self = Self {
        delegate_in_place: true,
        pre_within_cap: false,
        low_density: LowDensityGate::AdmitAll,
        phase_b: PhaseBMode::Orig16,
        priv_outq: false,
    };

    pub const A2_INPLACE_CAP: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::AdmitAll,
        phase_b: PhaseBMode::Orig16,
        priv_outq: false,
    };

    pub const R1_PARITY: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::ShippedFloor,
        phase_b: PhaseBMode::Orig16,
        priv_outq: false,
    };

    pub const R2_PARITY_PAT: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::MinRecsFloor(1024),
        phase_b: PhaseBMode::Orig16,
        priv_outq: false,
    };

    pub const V1_CHUNKLONG: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::ShippedFloor,
        phase_b: PhaseBMode::ChunkLong16,
        priv_outq: false,
    };

    pub const V2_PACKED32: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::ShippedFloor,
        phase_b: PhaseBMode::Packed32ChunkLong,
        priv_outq: false,
    };

    pub const V3_CL_PRIVOUTQ: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::ShippedFloor,
        phase_b: PhaseBMode::ChunkLong16,
        priv_outq: true,
    };

    pub const V4_P32_PRIVOUTQ: Self = Self {
        delegate_in_place: true,
        pre_within_cap: true,
        low_density: LowDensityGate::ShippedFloor,
        phase_b: PhaseBMode::Packed32ChunkLong,
        priv_outq: true,
    };
}

#[inline(always)]
fn lazy_counts_admit(records: usize, n: usize) -> bool {
    records * LAZY_DENSITY.1 < n * LAZY_DENSITY.0 && records * 64 >= n
}

#[inline(always)]
fn cap_dense(n: usize) -> Cap {
    Cap {
        m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
        strips: DENSE_STRIPS,
    }
}

/// Exact shipped `OpenCells::cap`, parameterized only by `LowDensityGate`.
#[inline(always)]
pub fn route_cap(records: usize, n: usize, p: u32, gate: LowDensityGate) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        return None;
    }
    let below_floor = records * 64 < n;
    if below_floor {
        return match gate {
            LowDensityGate::AdmitAll => Some(Cap::NONE),
            LowDensityGate::ShippedFloor => None,
            LowDensityGate::MinRecsFloor(min_r) => {
                if records >= min_r {
                    Some(Cap::NONE)
                } else {
                    None
                }
            }
        };
    }
    if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if records * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(cap_dense(n))
    } else {
        None
    }
}

/// Exact copy of shipped `src/open.rs::within_cap`.
pub fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    let mut pos = 0u32;
    let mut m = 0u32;
    let mut ns = 0usize;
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

#[inline(always)]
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
fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &Spill,
    heads: &Heads,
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
        let mut queue = outq_slot4::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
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
pub struct RescuedFwdKernel {
    spill: Spill,
    endpoint: EndpointScratch,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    words32: Vec<[u8; INLINE32]>,
    arena_orig: ArenaFwd<2048>,
    arena_pad: ArenaPadded,
    outq_buf: Vec<u8>,
}

impl RescuedFwdKernel {
    pub fn scratch_bytes(&self) -> usize {
        self.spill.scratch_bytes()
            + self.endpoint.scratch_bytes()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.words32.capacity() * INLINE32
            + self.arena_orig.scratch_bytes()
            + self.arena_pad.scratch_bytes()
            + self.outq_buf.capacity()
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(edges: &mut Vec<u32>, at: usize, cap_strips: usize) {
        let need = (at + 3)
            .max(2 * edges.len())
            .max(1024)
            .min(cap_strips.saturating_mul(3));
        edges.reserve_exact(need - edges.len());
        edges.resize(need, 0);
    }

    pub fn try_run(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        cfg: KernelConfig,
    ) -> bool {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let qlen = n + INLINE;
        let pass1_res = if cfg.priv_outq {
            if self.outq_buf.len() < qlen {
                let target = if n >= 65_536 {
                    (900_000 + INLINE).max(qlen)
                } else {
                    qlen
                };
                if self.outq_buf.capacity() < target {
                    self.outq_buf
                        .reserve_exact(target - self.outq_buf.len());
                }
                self.outq_buf.resize(target, 0);
            }
            let mut qbuf = std::mem::take(&mut self.outq_buf);
            let res = self.pass1_slot4(records, p, cap, &mut qbuf[..qlen]);
            self.outq_buf = qbuf;
            res
        } else {
            out.resize(qlen, 0);
            self.pass1_slot4(records, p, cap, out)
        };
        let Some((heads, thick_rows, thin, thick, m, mark, ns)) = pass1_res else {
            return false;
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n as u32);
        let first = starts(all);
        let mut write = starts(thick);

        let need = match cfg.phase_b {
            PhaseBMode::Packed32ChunkLong => arena_words_p32(ns, m as usize),
            _ => arena_words_aos6(ns, m as usize),
        };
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
        if n >= 65_536 && self.spelling.capacity() < 48 * 1024 {
            self.spelling
                .reserve_exact(48 * 1024 - self.spelling.capacity());
        }

        let (cursors, num_words) = match cfg.phase_b {
            PhaseBMode::Packed32ChunkLong => {
                let c = induced_aos6_packed32(
                    &mut self.endpoint,
                    &mut self.edges,
                    &mut self.bands,
                    &mut self.spelling,
                    &mut self.words32,
                    ns,
                    n as u32,
                    m,
                    &thin,
                );
                (c, self.words32.len())
            }
            PhaseBMode::ChunkLong16 => {
                let c = induced_aos6_overlay::<false>(
                    &mut self.endpoint,
                    &mut self.edges,
                    &mut self.bands,
                    &mut self.spelling,
                    &mut self.inline16,
                    &mut self.lens,
                    ns,
                    n as u32,
                    m,
                    &thin,
                );
                self.spelling.resize(self.spelling.len() + SPELLING_PAD, 0);
                (c, self.lens.len())
            }
            PhaseBMode::Orig16 => {
                let c = induced_aos6_overlay::<false>(
                    &mut self.endpoint,
                    &mut self.edges,
                    &mut self.bands,
                    &mut self.spelling,
                    &mut self.inline16,
                    &mut self.lens,
                    ns,
                    n as u32,
                    m,
                    &thin,
                );
                (c, self.lens.len())
            }
        };

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = num_words - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        let qsrc: &[u8] = if cfg.priv_outq {
            &self.outq_buf[..qlen]
        } else {
            &out[..]
        };
        wire_fwd_edges::<FOLD_CHUNK, FOLD_STRIDE>(
            qsrc,
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges[..m as usize],
            &mut self.extra,
        );

        match cfg.phase_b {
            PhaseBMode::Orig16 => {
                if lanes_fwd_decoupled::fits(wide, num_words, m, bits, 32) {
                    walk_fwd_decoupled::<8, 32, 2048, 128, false>(
                        &mut self.edges[..m as usize],
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n,
                        mark,
                        bits,
                        &mut self.arena_orig,
                        out,
                        None,
                    );
                } else {
                    emit_fwd(
                        &self.edges[..m as usize],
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
            PhaseBMode::ChunkLong16 => {
                if fits_v3(wide, num_words, m, bits, 32) {
                    walk_fwd_chunklong(
                        &mut self.edges[..m as usize],
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n,
                        mark,
                        bits,
                        &mut self.arena_pad,
                        out,
                    );
                } else {
                    emit_fwd(
                        &self.edges[..m as usize],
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
            PhaseBMode::Packed32ChunkLong => {
                if fits_v3(wide, num_words, m, bits, 32) {
                    walk_fwd_packed32(
                        &mut self.edges[..m as usize],
                        &self.spelling,
                        &self.words32,
                        n,
                        mark,
                        bits,
                        &mut self.arena_pad,
                        out,
                    );
                } else {
                    emit_fwd_p32(
                        &self.edges[..m as usize],
                        &self.extra,
                        &self.spelling,
                        &self.words32,
                        n,
                        mark,
                        bits,
                        out,
                    );
                }
            }
        }
        true
    }

    #[inline(never)]
    #[allow(clippy::type_complexity)]
    fn pass1_slot4(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> Option<(Heads, [u32; 256], [u32; 256], [u32; 256], u32, u32, usize)> {
        let mut queues = QueuesOf::<FOLD_CHUNK, FOLD_STRIDE>::new(out, &mut self.spill, cap.m);
        let mut thick_rows = [0u32; 256];
        let mut thick = [0u32; 256];
        let mut ns = 0usize;
        let mut m = 0u32;
        let mut mark = 0u32;
        let mut pos = 0u32;
        let mut prev_c = u16::MAX;
        let mut i = 0usize;
        let rlen = records.len();
        let cap_strips = cap.strips;
        let edges = &mut self.edges;

        let push_thick = |edges: &mut Vec<u32>,
                          queues: &QueuesOf<FOLD_CHUNK, FOLD_STRIDE>,
                          thick_rows: &mut [u32; 256],
                          thick: &mut [u32; 256],
                          ns: &mut usize,
                          c: u8,
                          x: u32,
                          w: u32| {
            let a = usize::from(c);
            if *ns < cap_strips {
                let at = 3 * *ns;
                if edges.len() < at + 3 {
                    Self::grow_edges(edges, at, cap_strips);
                }
                edges[at] = x;
                edges[at + 1] = queues.exact_thin_a(a) + thick_rows[a];
                edges[at + 2] = (w << 8) | u32::from(c);
            }
            *ns += 1;
            thick[a] += 1;
            thick_rows[a] += w;
        };

        while i < rlen {
            let chunk_end = (i + 256).min(rlen);
            let no_epoch = (m & 0xFFFF) + ((chunk_end - i) as u32) * LIMIT < (1 << 16);
            if pos > p && no_epoch {
                while i < chunk_end {
                    let rec = records[i];
                    let c = rec >> 8;
                    let w = u32::from(rec & 0xFF);
                    if c == prev_c {
                        let _ = queues;
                        return self.pass1_slot4_fallback(records, p, cap, out);
                    }
                    if w <= LIMIT {
                        let a = usize::from(c as u8);
                        queues.push_thin_slot8::<true>(a, m, w);
                        m += w;
                        pos += w;
                        prev_c = c;
                        i += 1;
                    } else {
                        let mut width = w;
                        i += 1;
                        while i < rlen && (records[i] >> 8) == c {
                            width += u32::from(records[i] & 0xFF);
                            i += 1;
                        }
                        let byte = c as u8;
                        push_thick(
                            edges,
                            &queues,
                            &mut thick_rows,
                            &mut thick,
                            &mut ns,
                            byte,
                            pos,
                            width,
                        );
                        pos += width;
                        prev_c = c;
                        break;
                    }
                }
            } else {
                while i < chunk_end {
                    let rec = records[i];
                    let c = rec >> 8;
                    let w = u32::from(rec & 0xFF);
                    if c == prev_c {
                        let _ = queues;
                        return self.pass1_slot4_fallback(records, p, cap, out);
                    }
                    if w <= LIMIT {
                        let a = usize::from(c as u8);
                        if pos <= p && p - pos < w {
                            mark = m + (p - pos);
                        }
                        queues.push_thin_slot8::<false>(a, m, w);
                        m += w;
                        pos += w;
                        prev_c = c;
                        i += 1;
                    } else {
                        let mut width = w;
                        i += 1;
                        while i < rlen && (records[i] >> 8) == c {
                            width += u32::from(records[i] & 0xFF);
                            i += 1;
                        }
                        let byte = c as u8;
                        let a = usize::from(byte);
                        if p.wrapping_sub(pos) >= width {
                            push_thick(
                                edges,
                                &queues,
                                &mut thick_rows,
                                &mut thick,
                                &mut ns,
                                byte,
                                pos,
                                width,
                            );
                        } else {
                            let end = pos + width;
                            if pos < p {
                                push_thick(
                                    edges,
                                    &queues,
                                    &mut thick_rows,
                                    &mut thick,
                                    &mut ns,
                                    byte,
                                    pos,
                                    p - pos,
                                );
                            }
                            mark = m;
                            queues.push_thin_slot8::<false>(a, m, 1);
                            m += 1;
                            if p + 1 < end {
                                push_thick(
                                    edges,
                                    &queues,
                                    &mut thick_rows,
                                    &mut thick,
                                    &mut ns,
                                    byte,
                                    p + 1,
                                    end - p - 1,
                                );
                            }
                        }
                        pos += width;
                        prev_c = c;
                        break;
                    }
                }
            }
        }
        let mut thin = [0u32; 256];
        for (a, t) in thin.iter_mut().enumerate() {
            *t = queues.exact_thin_a(a);
        }
        let heads = queues.heads();
        if queues.over() || m > cap.m || ns > cap.strips {
            return None;
        }
        Some((heads, thick_rows, thin, thick, m, mark, ns))
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::type_complexity)]
    fn pass1_slot4_fallback(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> Option<(Heads, [u32; 256], [u32; 256], [u32; 256], u32, u32, usize)> {
        let mut queues = QueuesOf::<FOLD_CHUNK, FOLD_STRIDE>::new(out, &mut self.spill, cap.m);
        let mut thick_rows = [0u32; 256];
        let mut thick = [0u32; 256];
        let mut ns = 0usize;
        let mut m = 0u32;
        let mut mark = 0u32;
        let cap_strips = cap.strips;
        let edges = &mut self.edges;

        let mut pos = 0u32;
        let mut i = 0usize;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut width = u32::from(rec & 255);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                width += u32::from(records[i] & 255);
                i += 1;
            }
            let a = usize::from(c);
            if width <= LIMIT {
                if p.wrapping_sub(pos) < width {
                    mark = m + (p - pos);
                }
                queues.push_thin_slot8::<false>(a, m, width);
                m += width;
            } else if p.wrapping_sub(pos) >= width {
                if ns < cap_strips {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        Self::grow_edges(edges, at, cap_strips);
                    }
                    edges[at] = pos;
                    edges[at + 1] = queues.exact_thin_a(a) + thick_rows[a];
                    edges[at + 2] = (width << 8) | u32::from(c);
                }
                ns += 1;
                thick[a] += 1;
                thick_rows[a] += width;
            } else {
                let end = pos + width;
                if pos < p {
                    let w = p - pos;
                    if ns < cap_strips {
                        let at = 3 * ns;
                        if edges.len() < at + 3 {
                            Self::grow_edges(edges, at, cap_strips);
                        }
                        edges[at] = pos;
                        edges[at + 1] = queues.exact_thin_a(a) + thick_rows[a];
                        edges[at + 2] = (w << 8) | u32::from(c);
                    }
                    ns += 1;
                    thick[a] += 1;
                    thick_rows[a] += w;
                }
                mark = m;
                queues.push_thin_slot8::<false>(a, m, 1);
                m += 1;
                if p + 1 < end {
                    let w = end - p - 1;
                    if ns < cap_strips {
                        let at = 3 * ns;
                        if edges.len() < at + 3 {
                            Self::grow_edges(edges, at, cap_strips);
                        }
                        edges[at] = p + 1;
                        edges[at + 1] = queues.exact_thin_a(a) + thick_rows[a];
                        edges[at + 2] = (w << 8) | u32::from(c);
                    }
                    ns += 1;
                    thick[a] += 1;
                    thick_rows[a] += w;
                }
            }
            pos += width;
        }
        let mut thin = [0u32; 256];
        for (a, t) in thin.iter_mut().enumerate() {
            *t = queues.exact_thin_a(a);
        }
        let heads = queues.heads();
        if queues.over() || m > cap.m || ns > cap.strips {
            return None;
        }
        Some((heads, thick_rows, thin, thick, m, mark, ns))
    }
}

/// Zero-cost compile-time configuration tag for `BzReader::parallel_lazy_as::<ArmCells<...>>`.
pub trait ArmSpec: Default + Send + 'static {
    const CONFIG: KernelConfig;
}

macro_rules! define_arm {
    ($name:ident, $cfg:expr) => {
        #[derive(Default)]
        pub struct $name;
        impl ArmSpec for $name {
            const CONFIG: KernelConfig = $cfg;
        }
    };
}

define_arm!(A1InplaceSpec, KernelConfig::A1_INPLACE);
define_arm!(A2InplaceCapSpec, KernelConfig::A2_INPLACE_CAP);
define_arm!(R1ParitySpec, KernelConfig::R1_PARITY);
define_arm!(R2ParityPatSpec, KernelConfig::R2_PARITY_PAT);
define_arm!(V1ChunkLongSpec, KernelConfig::V1_CHUNKLONG);
define_arm!(V2Packed32Spec, KernelConfig::V2_PACKED32);
define_arm!(V3ClPrivOutqSpec, KernelConfig::V3_CL_PRIVOUTQ);
define_arm!(V4P32PrivOutqSpec, KernelConfig::V4_P32_PRIVOUTQ);

pub struct RescuedFwdCells<S: ArmSpec> {
    pub kernel: RescuedFwdKernel,
    pub fallback: mibz2::bwt::Segmented,
    _spec: std::marker::PhantomData<S>,
}

impl<S: ArmSpec> Default for RescuedFwdCells<S> {
    fn default() -> Self {
        Self {
            kernel: RescuedFwdKernel::default(),
            fallback: mibz2::bwt::Segmented::default(),
            _spec: std::marker::PhantomData,
        }
    }
}

impl<S: ArmSpec> mibz2::bwt::InverseBwt for RescuedFwdCells<S> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.fallback.invert(ll, counts, orig_ptr, out);
    }

    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {
        if S::CONFIG.delegate_in_place {
            self.fallback.invert_in_place(ll, counts, orig_ptr)
        } else {
            false
        }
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
        self.fallback
            .invert_checkpointed(ll, counts, checkpoints, orig_ptr, out);
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &mibz2::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: mibz2::Kernels,
    ) -> bool {
        let recs = r.records();
        let cfg = S::CONFIG;
        if let Some(cap) = route_cap(recs.len(), n, orig_ptr, cfg.low_density) {
            if cfg.pre_within_cap
                && cap.m != u32::MAX
                && !lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, orig_ptr, LIMIT, cap)
            {
                return self.fallback.invert_runs(r, n, orig_ptr, out, k);
            }
            if self.kernel.try_run(recs, n, orig_ptr, cap, out, cfg) {
                return true;
            }
        }
        self.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}

pub type A1InplaceCells = RescuedFwdCells<A1InplaceSpec>;
pub type A2InplaceCapCells = RescuedFwdCells<A2InplaceCapSpec>;
pub type R1ParityCells = RescuedFwdCells<R1ParitySpec>;
pub type R2ParityPatCells = RescuedFwdCells<R2ParityPatSpec>;
pub type V1ChunkLongCells = RescuedFwdCells<V1ChunkLongSpec>;
pub type V2Packed32Cells = RescuedFwdCells<V2Packed32Spec>;
pub type V3ClPrivOutqCells = RescuedFwdCells<V3ClPrivOutqSpec>;
pub type V4P32PrivOutqCells = RescuedFwdCells<V4P32PrivOutqSpec>;

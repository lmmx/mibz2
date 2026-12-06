#![forbid(unsafe_code)]
//! Zero-`OutQ16` Backward-LF `OpenCells` kernel (`OpenLfKernel`) composed with:
//! - Direct AVX2-MTF -> thin-only `OpenLF` Pass 1 (`DirectLfState`: `thin_runs: Vec<u16>` +
//!   thick strips pushed straight into `edges[3*ns..]`, `0 B` `OutQ16`, `0 B` `OutQ16` `memset`),
//! - Exact `O(pos)` linear-merge `reconstruct_ll_from_openlf` for zero-replay chimeric bailout,
//! - Zero-heap `OverlaidAos6` endpoint induction (`0 B` extra scratch, standard left-aligned
//!   `inline16` for `CO-L1RC-LF`, right-aligned for `BackRa` ablation),
//! - Thin-only sequential `wire_lf_thin` (zero thick-strip checks, zero `c == prev_c`, zero
//!   `mark_thick_rec`),
//! - **L2-hot `u16_buf` buffer reuse**: `thin_runs` is reused in place as Phase-A's `tape: Vec<u16>`
//!   for dense-anchor reverse-read `CO-L1RC-LF` (`S in {16, 32, 64}`, `K in {8, 12}`, `SLAB in {8K, 16K}`).

use super::backra_lf::{self, emit_lf, walk_decoupled, ArenaLf, WalkTelemetry};
use super::cycle_tape_lf::{walk_cycle_rle_crc_with_tape, CycleArena, CycleSpec, CycleTelemetry};
use super::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch, INLINE,
};
use super::Cap;
use mibz2::{crc, rle, ErrorKind, Kernels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfBackend {
    /// Decoupled `BackRa` (`K=8, S=32, SLAB=2048, B=128`) + stitched `bwt_out` + `unrle` + `crc32`.
    BackRaK8S32,
    /// Reverse-read cycle-ordered `CO-L1RC-LF` reusing `u16_buf` (`0 B` `bwt_out`, `0 B` `lanes`).
    CycleReverse(CycleSpec),
}

impl LfBackend {
    #[inline]
    pub const fn is_cycle_fused(self) -> bool {
        matches!(self, Self::CycleReverse(_))
    }
}

/// Pass-1 metadata accumulated directly during chunk-streamed AVX2 MTF (or from `V2MaximalSink`
/// for the `V0_lf_v2_backra` unfused-MTF ablation).
#[derive(Clone, Copy)]
pub struct DirectLfPass {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub pos: u32,
}

impl Default for DirectLfPass {
    fn default() -> Self {
        Self {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            ns: 0,
            pos: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenHeapBreakdown {
    pub edges_bytes: usize,
    pub u16_buf_bytes: usize,
    pub outq_bytes: usize,
    pub endpoint_aux_bytes: usize,
    pub words_bytes: usize,
    pub walk_arena_bytes: usize,
    pub bwt_out_bytes: usize,
}

impl OpenHeapBreakdown {
    pub fn total_bytes(&self) -> usize {
        self.edges_bytes
            + self.u16_buf_bytes
            + self.outq_bytes
            + self.endpoint_aux_bytes
            + self.words_bytes
            + self.walk_arena_bytes
            + self.bwt_out_bytes
    }

    pub fn max_with(&mut self, o: Self) {
        self.edges_bytes = self.edges_bytes.max(o.edges_bytes);
        self.u16_buf_bytes = self.u16_buf_bytes.max(o.u16_buf_bytes);
        self.outq_bytes = self.outq_bytes.max(o.outq_bytes);
        self.endpoint_aux_bytes = self.endpoint_aux_bytes.max(o.endpoint_aux_bytes);
        self.words_bytes = self.words_bytes.max(o.words_bytes);
        self.walk_arena_bytes = self.walk_arena_bytes.max(o.walk_arena_bytes);
        self.bwt_out_bytes = self.bwt_out_bytes.max(o.bwt_out_bytes);
    }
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

/// Reusable scratch for Zero-`OutQ16` Backward `OpenLF`.
///
/// Notice the buffer-reuse duality: `u16_buf` holds `thin_runs` during Direct AVX2-MTF Pass 1
/// and `wire_lf_thin`, and is immediately cleared (keeping its L2-hot capacity) and reused as
/// Phase-A's `tape: Vec<u16>` inside `walk_cycle_rle_crc_with_tape::<true>`.
#[derive(Default)]
pub struct OpenLfKernel {
    pub endpoint: EndpointScratch,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    /// Shared L2-hot `Vec<u16>`: `thin_runs` in Pass 1 & `wire_lf_thin`, then `tape` in `CO-L1RC-LF`.
    pub u16_buf: Vec<u16>,
    /// Used only by `CO-L1RC-LF` arms (`0 B` `bwt_out`, `0 B` `BackRa` arena).
    pub cycle_arena: CycleArena,
    /// Used only by `BackRa` ablation arms (`V0_lf_v2_backra`, `V1_lf_dmtf_backra`).
    pub backra_arena: ArenaLf<2048>,
    pub backra_tel: WalkTelemetry,
}

impl OpenLfKernel {
    pub fn heap_breakdown(&self, bwt_out_cap: usize) -> OpenHeapBreakdown {
        OpenHeapBreakdown {
            edges_bytes: self.edges.capacity() * 4 + self.extra.capacity() * 4,
            u16_buf_bytes: self.u16_buf.capacity() * 2,
            outq_bytes: 0,
            endpoint_aux_bytes: self.endpoint.scratch_bytes()
                + self.bands.capacity() * std::mem::size_of::<Band>(),
            words_bytes: self.spelling.capacity()
                + self.inline16.capacity() * INLINE
                + self.lens.capacity(),
            walk_arena_bytes: self.cycle_arena.scratch_bytes() + self.backra_arena.scratch_bytes(),
            bwt_out_bytes: bwt_out_cap,
        }
    }

    pub fn cycle_telemetry(&self) -> CycleTelemetry {
        self.cycle_arena.telemetry
    }

    pub fn backra_telemetry(&self) -> WalkTelemetry {
        self.backra_tel
    }

    #[cold]
    #[inline(never)]
    pub fn grow_edges(edges: &mut Vec<u32>, at: usize, cap_strips: usize) {
        let need = (at + 3)
            .max(2 * edges.len())
            .max(1024)
            .min(cap_strips.saturating_mul(3).max(at + 3));
        edges.reserve_exact(need - edges.len());
        edges.resize(need, 0);
    }

    /// Push one thick strip `(x, f.thin[c] + f.thick_rows[c], (w << 8) | c)` into `edges[3*ns..]`.
    #[inline(always)]
    pub fn push_thick_strip(
        f: &mut DirectLfPass,
        edges: &mut Vec<u32>,
        cap_strips: usize,
        c: u8,
        x: u32,
        w: u32,
    ) {
        let a = usize::from(c);
        if f.ns < cap_strips {
            let at = 3 * f.ns;
            if edges.len() < at + 3 {
                Self::grow_edges(edges, at, cap_strips);
            }
            edges[at] = x;
            edges[at + 1] = f.thin[a] + f.thick_rows[a];
            edges[at + 2] = (w << 8) | u32::from(c);
        }
        f.ns += 1;
        f.thick[a] += 1;
        f.thick_rows[a] += w;
    }

    /// Exact `O(pos)` linear merge reconstructing BWT column `L[0..f.pos]` into `ll` from
    /// `(thin_runs, edges[0..3*f.ns])` when a chimeric dense block bails out mid-block to
    /// `ColumnDirect` (`zero` Huffman re-decode!).
    ///
    /// Invariant: `edges[3*ti]` stores thick strips in strictly increasing `x = pos` order, and
    /// `thin_runs` stores every thin run `(c << 8) | w` in exact `pos` order between thick strips.
    #[cold]
    #[inline(never)]
    pub fn reconstruct_ll_prefix(
        f: &DirectLfPass,
        thin_runs: &[u16],
        edges: &[u32],
        ll: &mut Vec<u8>,
        counts: &mut [u32; 256],
    ) {
        let total = f.pos as usize;
        ll.clear();
        if ll.capacity() < total {
            ll.reserve(total - ll.capacity());
        }
        for (a, slot) in counts.iter_mut().enumerate() {
            *slot = f.thin[a] + f.thick_rows[a];
        }
        let mut cur_pos = 0u32;
        let mut ti = 0usize;
        let mut ri = 0usize;
        let ns = f.ns;
        let n_thin = thin_runs.len();
        while ti < ns || ri < n_thin {
            if ti < ns && edges[3 * ti] == cur_pos {
                let packed = edges[3 * ti + 2];
                let c = (packed & 0xFF) as u8;
                let w = packed >> 8;
                let cur = ll.len();
                ll.resize(cur + w as usize, c);
                cur_pos += w;
                ti += 1;
            } else {
                debug_assert!(ri < n_thin);
                let rec = thin_runs[ri];
                let c = (rec >> 8) as u8;
                let w = u32::from(rec & 0xFF);
                let cur = ll.len();
                ll.resize(cur + w as usize, c);
                cur_pos += w;
                ri += 1;
            }
        }
        debug_assert_eq!(cur_pos, f.pos);
        debug_assert_eq!(ll.len(), total);
    }

    /// Pass 1 from `V2MaximalSink.maximal: &[u32]` (for `V0_lf_v2_backra` unfused-MTF ablation
    /// and exhaustive unit tests on arbitrary BWT columns).
    #[inline(never)]
    pub fn pass1_from_maxruns(
        &mut self,
        maximal: &[u32],
        p: u32,
        limit: u32,
        cap: Cap,
    ) -> Option<DirectLfPass> {
        let mut f = DirectLfPass::default();
        self.u16_buf.clear();
        let cap_strips = cap.strips.min(65_536);
        let mut pos = 0u32;

        for &packed in maximal {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if w == 0 {
                continue;
            }
            if w <= limit {
                if p.wrapping_sub(pos) < w {
                    f.mark = f.m + (p - pos);
                }
                f.thin[usize::from(c)] += w;
                f.m += w;
                self.u16_buf.push((u16::from(c) << 8) | (w as u16));
            } else if p.wrapping_sub(pos) >= w {
                Self::push_thick_strip(&mut f, &mut self.edges, cap_strips, c, pos, w);
            } else {
                let end = pos + w;
                if pos < p {
                    Self::push_thick_strip(&mut f, &mut self.edges, cap_strips, c, pos, p - pos);
                }
                f.mark = f.m;
                f.thin[usize::from(c)] += 1;
                f.m += 1;
                self.u16_buf.push((u16::from(c) << 8) | 1);
                if p + 1 < end {
                    Self::push_thick_strip(
                        &mut f,
                        &mut self.edges,
                        cap_strips,
                        c,
                        p + 1,
                        end - p - 1,
                    );
                }
            }
            pos += w;
            if f.m > cap.m || f.ns > cap.strips {
                return None;
            }
        }
        f.pos = pos;
        Some(f)
    }

    /// Complete `OpenLF` from `DirectLfPass` (with `thin_runs` in `self.u16_buf` and thick strips
    /// in `self.edges[..3*f.ns]`):
    /// 1. `OverlaidAos6` endpoint induction (`0 B` extra heap)
    /// 2. Thin-only sequential `wire_lf_thin` (`edges[..m]` written sequentially)
    /// 3. Backend:
    ///    - `LfBackend::CycleReverse(spec)`: reuses L2-hot `self.u16_buf` as `tape` for dense-anchor
    ///      reverse-read `CO-L1RC-LF` -> direct RLE1+CRC32 into `out` (`0 B` `bwt_out`), returning `Ok(crc)`.
    ///    - `LfBackend::BackRaK8S32`: `BackRa` decoupled walk into `bwt_out` -> `rle::unrle` + `crc32`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn finish_and_decode(
        &mut self,
        f: &DirectLfPass,
        n: u32,
        backend: LfBackend,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        let DirectLfPass {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            ns,
            pos: _,
        } = *f;
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        debug_assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);

        let need = arena_words_aos6(ns, m as usize + 16);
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

        let right_align = matches!(backend, LfBackend::BackRaK8S32);
        let cursors = if right_align {
            induced_aos6_overlay::<true>(
                &mut self.endpoint,
                &mut self.edges,
                &mut self.bands,
                &mut self.spelling,
                &mut self.inline16,
                &mut self.lens,
                ns,
                n,
                m,
                &thin,
            )
        } else {
            induced_aos6_overlay::<false>(
                &mut self.endpoint,
                &mut self.edges,
                &mut self.bands,
                &mut self.spelling,
                &mut self.inline16,
                &mut self.lens,
                ns,
                n,
                m,
                &thin,
            )
        };

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        let need_edges = m as usize + 16;
        if self.edges.len() < need_edges {
            self.edges.resize(need_edges, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        if !wide {
            wire_lf_thin_narrow(
                &self.u16_buf,
                &self.bands,
                &cursors,
                &thin,
                bits,
                m as usize,
                &mut self.edges[..m as usize + 16],
            );
        } else {
            wire_lf_thin_wide(
                &self.u16_buf,
                &self.bands,
                &cursors,
                &thin,
                m as usize,
                &mut self.edges[..m as usize],
                &mut self.extra[..m as usize],
            );
        }

        match backend {
            LfBackend::CycleReverse(spec) => {
                // `self.u16_buf` just held `thin_runs` and is now dead & L2-hot: reuse it directly
                // as Phase-A's `tape: Vec<u16>` inside `walk_cycle_rle_crc_with_tape::<true>`.
                walk_cycle_rle_crc_with_tape::<true>(
                    spec,
                    &mut self.edges[..m as usize],
                    &self.extra,
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n as usize,
                    mark,
                    bits,
                    &mut self.u16_buf,
                    &mut self.cycle_arena,
                    out,
                    kernels,
                )
            }
            LfBackend::BackRaK8S32 => {
                bwt_out.clear();
                if backra_lf::fits(wide, self.lens.len(), m, bits, 32) {
                    walk_decoupled::<8, 32, 2048, 128, false, false, true>(
                        &mut self.edges[..m as usize],
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n as usize,
                        mark,
                        bits,
                        &mut self.backra_arena,
                        bwt_out,
                        Some(&mut self.backra_tel),
                    );
                } else {
                    self.backra_tel.blocks_fallback += 1;
                    emit_lf::<true>(
                        &self.edges[..m as usize],
                        &self.extra,
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n as usize,
                        mark,
                        bits,
                        bwt_out,
                    );
                }
                out.clear();
                rle::unrle(bwt_out, out, kernels)?;
                Ok(crc::crc32(out, kernels))
            }
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_cross_rv(
    a: usize,
    mut w: u32,
    mut j: usize,
    bands: &[Band],
    bits: u32,
    cur_band: &mut [u32; 256],
    cur_rv: &mut [u64; 256],
    edges: &mut [u32],
) -> usize {
    let rv = cur_rv[a];
    let mut rem = (rv >> 32) as u32;
    let mut val = rv as u32;
    let mut ci = cur_band[a] as usize;
    while w > 0 {
        if rem == 0 {
            ci += 1;
            let b = bands[ci];
            let bstart = bands[ci - 1].end();
            rem = b.end() - bstart;
            val = (b.code() << bits) | b.dst();
        }
        let take = w.min(rem);
        let mut v = val;
        for e in &mut edges[j..j + take as usize] {
            *e = v;
            v = v.wrapping_add(1);
        }
        j += take as usize;
        val = val.wrapping_add(take);
        rem -= take;
        w -= take;
    }
    cur_band[a] = ci as u32;
    cur_rv[a] = (u64::from(rem) << 32) | u64::from(val);
    j
}

#[cold]
#[inline(never)]
fn wire_tail_5_to_16(dst: &mut [u32], v4: u32, rem_w: u32) {
    let mut v = v4;
    for e in &mut dst[..rem_w as usize] {
        *e = v;
        v = v.wrapping_add(1);
    }
}

/// Thin-only sequential `L`-order wiring of `edges_lf[0..m]` (V2 branchless `w <= 4` SIMD store).
///
/// Every entry in `thin_runs` is guaranteed to be a thin run `(a << 8) | w` with `1 <= w <= 16`
/// and exact sum `m`. V1 Callgrind `--branch-sim=yes` proved the `if w == 1 / else if w <= 4`
/// split caused `256,569` branch mispredictions (`27.4%` of total `Bcm` on `open_mid_rn`).
/// Because `edges_padded` is write-only during wiring (zero overlapping loads -> zero
/// store-forwarding stalls), unconditionally issuing one 16B `[v, v+1, v+2, v+3]` store for
/// all `w <= 16` and outlining `w > 4` (~3-6% of runs) into `#[cold] wire_tail_5_to_16`
/// eliminates the unpredictable `w == 1` branch completely.
#[inline(never)]
fn wire_lf_thin_narrow(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 16);
    let mut cur_band = [0u32; 256];
    let mut cur_rv = [0u64; 256];
    for a in 0..256 {
        if thin[a] > 0 {
            let ci = cursors[a];
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            cur_band[a] = ci as u32;
            let rem = b.end() - bstart;
            let val = (b.code() << bits) | b.dst();
            cur_rv[a] = (u64::from(rem) << 32) | u64::from(val);
        }
    }
    let mut j = 0usize;
    for &rec in thin_runs {
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let rv = cur_rv[a];
        let w64 = u64::from(w);
        let w_hi = w64 << 32;
        if rv >= w_hi && j < m {
            let v = rv as u32;
            let dst: &mut [u32; 4] = (&mut edges_padded[j..j + 4]).try_into().unwrap();
            *dst = [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)];
            if w > 4 {
                wire_tail_5_to_16(&mut edges_padded[j + 4..j + 16], v.wrapping_add(4), w - 4);
            }
            cur_rv[a] = rv.wrapping_sub(w_hi - w64);
            j += w as usize;
        } else {
            j = wire_cross_rv(
                a,
                w,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                &mut edges_padded[..m],
            );
        }
    }
    debug_assert_eq!(j, m);
}

#[cold]
#[inline(never)]
fn wire_lf_thin_wide(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    m: usize,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut cur_band = [0u32; 256];
    let mut cur_rem = [0u32; 256];
    let mut cur_dst = [0u32; 256];
    let mut cur_code = [0u32; 256];
    for a in 0..256 {
        if thin[a] > 0 {
            let ci = cursors[a];
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            cur_band[a] = ci as u32;
            cur_rem[a] = b.end() - bstart;
            cur_dst[a] = b.dst();
            cur_code[a] = b.code();
        }
    }
    let mut j = 0usize;
    for &rec in thin_runs {
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        while w > 0 {
            if cur_rem[a] == 0 {
                cur_band[a] += 1;
                let ci = cur_band[a] as usize;
                let b = bands[ci];
                let bstart = bands[ci - 1].end();
                cur_rem[a] = b.end() - bstart;
                cur_dst[a] = b.dst();
                cur_code[a] = b.code();
            }
            let take = w.min(cur_rem[a]);
            let mut dst = cur_dst[a];
            let code = cur_code[a];
            for k in 0..take as usize {
                edges[j + k] = dst;
                extra[j + k] = code;
                dst += 1;
            }
            j += take as usize;
            cur_dst[a] = dst;
            cur_rem[a] -= take;
            w -= take;
        }
    }
    debug_assert_eq!(j, m);
}

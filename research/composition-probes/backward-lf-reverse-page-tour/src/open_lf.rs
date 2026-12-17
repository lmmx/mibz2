//! Backward-`LF` Open construction (`A1_lf_safe`, `A2_lf_avx2`) + reverse-indexed paged tour.
//!
//! Eliminates `OutQ16` rank queues and `out` zero-fill completely:
//! - Pass 1 (`pass1_fast`) counts `thin[a]` and collects only thick strips (`w > limit`).
//! - Stage 2 (`endpoint_fwd::induced_out_scratch_flat`) runs unchanged v0.5.33 forward-order
//!   induction using dead `out[..]`.
//! - Stage 3 (`wire_lf_fast_narrow` / `wire_lf_fast_narrow_avx2`) writes `edges_lf[0..m]`
//!   100% sequentially in L-order from a 3 KiB L1d cursor table (`cur_band[256]`, `cur_rv[256]`),
//!   using scalar 4-wide (`A1`) or AVX2 8-wide `_mm256_add_epi32` ramps (`A2`).
//! - Stage 4 (`tour_rev::ArenaRev`) chases `edges_lf` in 8 lanes writing reverse-indexed 2-byte
//!   code pages, then spells forward with unchanged v0.5.33 `spell_codes_until_long` + 8 KiB
//!   fused RLE1+CRC settlement.

use crate::endpoint_fwd::{
    arena_words, induced_out_scratch_flat, Band, EndpointFwd, INLINE,
};
use crate::tour_rev::{ArenaRev, Run, SettleOutcome};
use mibz2::Kernels;

pub const LIMIT: u32 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireKind {
    SafeSeq,
    Avx2Ramp,
    Avx2Opt,
}

#[derive(Clone, Copy, Debug)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    /// Matches shipped `src/open.rs` `OpenCells::cap` dense admission (`0.10 <= r/n < 0.21`).
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: 256_000u32.min((n as u64 * 27 / 100) as u32),
            strips: 16_384,
        }
    }

    /// Exact mirror of shipped `src/open.rs` `OpenCells::cap(n, records.len())`.
    pub fn for_block(n: usize, rlen: usize) -> Option<Cap> {
        if n == 0 || n > 900_000 {
            return None;
        }
        if rlen * 10 < n {
            Some(Cap::NONE)
        } else if rlen * 100 < n * 21 {
            Some(Cap::dense(n))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
pub struct FirstPass {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub fast_records: bool,
    pub mark_thick_rec: usize,
}

impl Default for FirstPass {
    fn default() -> Self {
        FirstPass {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            ns: 0,
            fast_records: false,
            mark_thick_rec: usize::MAX,
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct StageTimings {
    pub pass1_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
    pub chase_ns: u64,
    pub spell_ns: u64,
    pub fallback_ns: u64,
    pub open_blocks: usize,
    pub fallback_blocks: usize,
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

#[derive(Default)]
pub struct OpenLfKernel {
    pub endpoint: EndpointFwd,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub tour: ArenaRev,
}

impl OpenLfKernel {
    pub fn scratch_bytes(&self) -> usize {
        self.endpoint.scratch_bytes()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.tour.scratch_bytes()
    }

    #[cold]
    #[inline(never)]
    pub fn grow_edges(edges: &mut Vec<u32>, at: usize, cap_strips: usize) {
        let need = (at + 3)
            .max(2 * edges.len())
            .max(1024)
            .min(cap_strips.saturating_mul(3));
        edges.reserve_exact(need - edges.len());
        edges.resize(need, 0);
    }

    #[inline(always)]
    pub fn push_thick_piece(
        f: &mut FirstPass,
        edges: &mut Vec<u32>,
        cap_strips: usize,
        c: u8,
        x: u32,
        w: u32,
        to_rel: u32,
    ) {
        let a = usize::from(c);
        if f.ns < cap_strips {
            let at = 3 * f.ns;
            if edges.len() < at + 3 {
                Self::grow_edges(edges, at, cap_strips);
            }
            edges[at] = x;
            edges[at + 1] = to_rel;
            edges[at + 2] = (w << 8) | u32::from(c);
        }
        f.ns += 1;
        f.thick[a] += 1;
        f.thick_rows[a] += w;
    }

    /// Generic safe Pass 1 (for non-injective synthetic columns).
    #[cold]
    #[inline(never)]
    fn pass1_generic(
        &mut self,
        records: &[u16],
        p: u32,
        limit: u32,
        cap: Cap,
    ) -> Option<FirstPass> {
        let mut f = FirstPass::default();
        let edges = &mut self.edges;
        let cap_strips = cap.strips;
        maximal(records, |c, pos, width| {
            split(c, pos, width, p, limit, |c, x, w, keep| {
                let a = usize::from(c);
                if keep {
                    if p.wrapping_sub(x) < w {
                        f.mark = f.m + (p - x);
                    }
                    f.thin[a] += w;
                    f.m += w;
                } else {
                    let to_rel = f.thin[a] + f.thick_rows[a];
                    Self::push_thick_piece(&mut f, edges, cap_strips, c, x, w, to_rel);
                }
            });
        });
        if f.m > cap.m || f.ns > cap.strips {
            return None;
        }
        Some(f)
    }

    /// Fast single-pass counting + thick-strip collection over `records`:
    /// Zero `OutQ16`, zero `out` writes, zero lookahead on thin runs (`w <= limit`).
    #[inline(never)]
    pub fn pass1_fast(
        &mut self,
        records: &[u16],
        p: u32,
        limit: u32,
        cap: Cap,
    ) -> Option<FirstPass> {
        let mut f = FirstPass::default();
        let cap_strips = cap.strips;
        let edges = &mut self.edges;
        let mut thin = [0u32; 256];
        let mut pos = 0u32;
        let mut m = 0u32;
        let mut mark = 0u32;
        let mut prev_c = u16::MAX;
        let mut i = 0usize;
        let rlen = records.len();
        while i < rlen {
            let rec = records[i];
            let c = rec >> 8;
            let w = u32::from(rec & 0xFF);
            if c == prev_c {
                return self.pass1_generic(records, p, limit, cap);
            }
            if w <= limit {
                if p.wrapping_sub(pos) < w {
                    mark = m + (p - pos);
                }
                thin[usize::from(c as u8)] += w;
                m += w;
                pos += w;
                prev_c = c;
                i += 1;
            } else {
                let rec_idx = i;
                let mut width = w;
                i += 1;
                if w == 127 {
                    while i < rlen && (records[i] >> 8) == c {
                        width += u32::from(records[i] & 0xFF);
                        i += 1;
                    }
                }
                let byte = c as u8;
                let a = usize::from(byte);
                if p.wrapping_sub(pos) >= width {
                    let to_rel = thin[a] + f.thick_rows[a];
                    Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, width, to_rel);
                } else {
                    let end = pos + width;
                    if pos < p {
                        let to_rel = thin[a] + f.thick_rows[a];
                        Self::push_thick_piece(
                            &mut f,
                            edges,
                            cap_strips,
                            byte,
                            pos,
                            p - pos,
                            to_rel,
                        );
                    }
                    mark = m;
                    f.mark_thick_rec = rec_idx;
                    thin[a] += 1;
                    m += 1;
                    if p + 1 < end {
                        let to_rel = thin[a] + f.thick_rows[a];
                        Self::push_thick_piece(
                            &mut f,
                            edges,
                            cap_strips,
                            byte,
                            p + 1,
                            end - p - 1,
                            to_rel,
                        );
                    }
                }
                pos += width;
                prev_c = c;
            }
        }
        f.thin = thin;
        f.m = m;
        f.mark = mark;
        f.fast_records = true;
        if f.m > cap.m || f.ns > cap.strips {
            return None;
        }
        Some(f)
    }

    /// Stages 2 & 3 (`endpoint::induced` + sequential `wire_lf`), leaving `edges[..m]` wired in
    /// backward `LF` orientation. Returns `(m, mark, bits, wide)`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induce_and_wire(
        &mut self,
        f: &FirstPass,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        wire_kind: WireKind,
        out: &mut Vec<u8>,
        mut timings: Option<&mut StageTimings>,
    ) -> (usize, u32, u32, bool) {
        let FirstPass {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            ns,
            fast_records,
            mark_thick_rec,
        } = *f;
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);

        let need = arena_words(ns, m as usize + 16);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }

        let t_ind = timings.as_ref().map(|_| std::time::Instant::now());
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

        // Ensure `out` is large enough for `FlatSlice` (`n + INLINE`), avoiding memset when
        // already sized from a previous block!
        if out.len() < n as usize + INLINE {
            out.resize(n as usize + INLINE, 0);
        }

        let cursors = induced_out_scratch_flat(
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
            &mut out[..],
        );
        if let (Some(t), Some(start)) = (timings.as_deref_mut(), t_ind) {
            t.induce_ns += start.elapsed().as_nanos() as u64;
        }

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

        let t_wire = timings.as_ref().map(|_| std::time::Instant::now());
        if fast_records && !wide {
            match wire_kind {
                WireKind::SafeSeq => wire_lf_fast_narrow_safe(
                    records,
                    limit,
                    mark_thick_rec,
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    m as usize,
                    &mut self.edges[..m as usize + 16],
                ),
                WireKind::Avx2Ramp => {
                    #[cfg(target_arch = "x86_64")]
                    if std::is_x86_feature_detected!("avx2") && limit <= 16 {
                        unsafe {
                            wire_lf_fast_narrow_avx2::<false>(
                                records,
                                limit,
                                mark_thick_rec,
                                &self.bands,
                                &cursors,
                                &thin,
                                bits,
                                m as usize,
                                &mut self.edges[..m as usize + 16],
                            );
                        }
                    } else {
                        wire_lf_fast_narrow_safe(
                            records,
                            limit,
                            mark_thick_rec,
                            &self.bands,
                            &cursors,
                            &thin,
                            bits,
                            m as usize,
                            &mut self.edges[..m as usize + 16],
                        );
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    wire_lf_fast_narrow_safe(
                        records,
                        limit,
                        mark_thick_rec,
                        &self.bands,
                        &cursors,
                        &thin,
                        bits,
                        m as usize,
                        &mut self.edges[..m as usize + 16],
                    );
                }
                WireKind::Avx2Opt => {
                    #[cfg(target_arch = "x86_64")]
                    if std::is_x86_feature_detected!("avx2") && limit <= 16 {
                        unsafe {
                            wire_lf_fast_narrow_avx2::<true>(
                                records,
                                limit,
                                mark_thick_rec,
                                &self.bands,
                                &cursors,
                                &thin,
                                bits,
                                m as usize,
                                &mut self.edges[..m as usize + 16],
                            );
                        }
                    } else {
                        wire_lf_fast_narrow_safe(
                            records,
                            limit,
                            mark_thick_rec,
                            &self.bands,
                            &cursors,
                            &thin,
                            bits,
                            m as usize,
                            &mut self.edges[..m as usize + 16],
                        );
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    wire_lf_fast_narrow_safe(
                        records,
                        limit,
                        mark_thick_rec,
                        &self.bands,
                        &cursors,
                        &thin,
                        bits,
                        m as usize,
                        &mut self.edges[..m as usize + 16],
                    );
                }
            }
        } else if !wide {
            wire_lf_records_narrow(
                records,
                p,
                limit,
                &self.bands,
                &cursors,
                &thin,
                bits,
                &mut self.edges[..m as usize],
            );
        } else {
            wire_lf_records_wide(
                records,
                p,
                limit,
                &self.bands,
                &cursors,
                &thin,
                &mut self.edges[..m as usize],
                &mut self.extra[..m as usize],
            );
        }
        if let (Some(t), Some(start)) = (timings, t_wire) {
            t.wire_ns += start.elapsed().as_nanos() as u64;
        }
        (m as usize, mark, bits, wide)
    }

    /// Full pure-BWT decode (`Pass1` + `Induce` + `Wire` + `Reverse-Page Tour`).
    #[allow(clippy::too_many_arguments)]
    pub fn try_run_bwt(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        wire_kind: WireKind,
        out: &mut Vec<u8>,
    ) -> Option<FirstPass> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let f = self.pass1_fast(records, p, limit, cap)?;
        let (m, mark, bits, wide) =
            self.induce_and_wire(&f, records, n as u32, p, limit, wire_kind, out, None);
        if !self.tour.try_walk_direct_rev(
            &mut self.edges[..m],
            !wide,
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            self.tour.emit_lf_fallback(
                &self.edges[..m],
                &self.extra,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                mark,
                bits,
                out,
            );
        }
        Some(f)
    }

    /// Full Open+RLE1+CRC decode from a completed `FirstPass` (used by both `A1`/`A2` and `A3`).
    #[allow(clippy::too_many_arguments)]
    pub fn finish_settle(
        &mut self,
        f: &FirstPass,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        wire_kind: WireKind,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
        mut timings: Option<&mut StageTimings>,
    ) -> Result<u32, ()> {
        let (m, mark, bits, wide) = self.induce_and_wire(
            f,
            records,
            n as u32,
            p,
            limit,
            wire_kind,
            out,
            timings.as_deref_mut(),
        );
        let (t_chase, t_spell) = match timings.as_deref_mut() {
            Some(t) => (Some(&mut t.chase_ns), Some(&mut t.spell_ns)),
            None => (None, None),
        };
        match self.tour.try_walk_settle_rev(
            &mut self.edges[..m],
            !wide,
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
            rle_runs,
            k,
            t_chase,
            t_spell,
        ) {
            SettleOutcome::Finished(crc) => Ok(crc),
            SettleOutcome::RetryFromRuns => Err(()),
            SettleOutcome::NotApplied => {
                self.tour.emit_lf_fallback(
                    &self.edges[..m],
                    &self.extra,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    mark,
                    bits,
                    out,
                );
                let mut unrl = Vec::with_capacity(out.len());
                mibz2::rle::unrle(out, &mut unrl, k).map_err(|_| ())?;
                *out = unrl;
                Ok(mibz2::crc::crc32(out, k))
            }
        }
    }

    /// Full Open+RLE1+CRC decode starting from `records` (`A1` / `A2`).
    #[allow(clippy::too_many_arguments)]
    pub fn try_run_settle(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        wire_kind: WireKind,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
        mut timings: Option<&mut StageTimings>,
    ) -> Option<Result<u32, ()>> {
        let t0 = timings.as_ref().map(|_| std::time::Instant::now());
        let f = self.pass1_fast(records, p, limit, cap)?;
        if let (Some(t), Some(start)) = (timings.as_deref_mut(), t0) {
            t.pass1_ns += start.elapsed().as_nanos() as u64;
        }
        Some(self.finish_settle(&f, records, n, p, limit, wire_kind, out, rle_runs, k, timings))
    }
}

// ---------------------------------------------------------------------------
// Sequential L-order edge wiring (`edges_lf[0..m]`)
// ---------------------------------------------------------------------------

#[inline(always)]
fn init_cursors_rv(
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    cur_band: &mut [u32; 256],
    cur_rv: &mut [u64; 256],
) {
    for a in 0..256 {
        if thin[a] == 0 {
            continue;
        }
        let ci = cursors[a];
        let b = bands[ci];
        let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
        cur_band[a] = ci as u32;
        let rem = b.end() - bstart;
        let val = (b.code() << bits) | b.dst();
        cur_rv[a] = (u64::from(rem) << 32) | u64::from(val);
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

/// `A1_lf_safe`: 100% safe sequential L-order `edges_lf` wiring using packed `u64` `cur_rv`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_fast_narrow_safe(
    records: &[u16],
    limit: u32,
    mark_thick_rec: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges: &mut [u32],
) {
    let mut cur_band = [0u32; 256];
    let mut cur_rv = [0u64; 256];
    init_cursors_rv(bands, cursors, thin, bits, &mut cur_band, &mut cur_rv);

    let mut j = 0usize;
    let mut i = 0usize;
    let rlen = records.len();
    while i < rlen {
        let rec = records[i];
        let a = usize::from(rec >> 8);
        let w = u32::from(rec & 0xFF);
        if w <= limit {
            i += 1;
            let rv = cur_rv[a];
            let w_hi = u64::from(w) << 32;
            if rv >= w_hi {
                let v = rv as u32;
                if w <= 4 {
                    edges[j..j + 4].copy_from_slice(&[
                        v,
                        v.wrapping_add(1),
                        v.wrapping_add(2),
                        v.wrapping_add(3),
                    ]);
                } else {
                    let mut x = v;
                    for e in &mut edges[j..j + w as usize] {
                        *e = x;
                        x = x.wrapping_add(1);
                    }
                }
                cur_rv[a] = rv - w_hi + u64::from(w);
                j += w as usize;
            } else {
                j = wire_cross_rv(a, w, j, bands, bits, &mut cur_band, &mut cur_rv, edges);
            }
        } else {
            let rec_idx = i;
            let c = rec >> 8;
            i += 1;
            if w == 127 {
                while i < rlen && (records[i] >> 8) == c {
                    i += 1;
                }
            }
            if rec_idx == mark_thick_rec {
                j = wire_cross_rv(a, 1, j, bands, bits, &mut cur_band, &mut cur_rv, edges);
            }
        }
    }
    assert_eq!(j, m);
}

/// `A2_lf_avx2`: AVX2 8-wide sequential ramp store (`_mm256_add_epi32` + `_mm256_storeu_si256`).
///
/// # Safety (B5)
/// - Caller verified AVX2 (`is_x86_feature_detected!("avx2")`) and `limit <= 16`.
/// - `edges.len() >= m + 16`, and total thin rows summed across `records` equal `m`, so for every
///   thin run `j + w <= m`, hence `j + 8 <= m + 8` and (when `w > 8`) `j + 16 <= m + 16 <= edges.len()`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn wire_lf_fast_narrow_avx2<const OPT: bool>(
    records: &[u16],
    limit: u32,
    mark_thick_rec: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges: &mut [u32],
) {
    use std::arch::x86_64::*;

    debug_assert!(limit <= 16 && edges.len() >= m + 16);
    let mut cur_band = [0u32; 256];
    let mut cur_rv = [0u64; 256];
    init_cursors_rv(bands, cursors, thin, bits, &mut cur_band, &mut cur_rv);

    let ramp0 = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let ramp1 = _mm256_setr_epi32(8, 9, 10, 11, 12, 13, 14, 15);
    let edges_ptr = edges.as_mut_ptr();

    let mut j = 0usize;
    let mut i = 0usize;
    let rlen = records.len();
    while i < rlen {
        let rec = *records.get_unchecked(i);
        let a = usize::from(rec >> 8);
        let w = u32::from(rec & 0xFF);
        if w <= limit {
            i += 1;
            let rv = *cur_rv.get_unchecked(a);
            let w_hi = u64::from(w) << 32;
            if rv >= w_hi {
                let v = rv as u32;
                debug_assert!(j + 8 <= edges.len());
                let base = _mm256_set1_epi32(v as i32);
                _mm256_storeu_si256(
                    edges_ptr.add(j) as *mut __m256i,
                    _mm256_add_epi32(base, ramp0),
                );
                if OPT {
                    // Unconditional 2nd 32B store (eliminates `w > 8` branch; safe since `j + 16 <= m + 16`).
                    debug_assert!(j + 16 <= edges.len());
                    _mm256_storeu_si256(
                        edges_ptr.add(j + 8) as *mut __m256i,
                        _mm256_add_epi32(base, ramp1),
                    );
                } else if w > 8 {
                    debug_assert!(j + 16 <= edges.len());
                    _mm256_storeu_si256(
                        edges_ptr.add(j + 8) as *mut __m256i,
                        _mm256_add_epi32(base, ramp1),
                    );
                }
                *cur_rv.get_unchecked_mut(a) = rv - w_hi + u64::from(w);
                j += w as usize;
            } else if OPT {
                // Inlined band advance (no #[cold] call overhead)
                let mut rem = (rv >> 32) as u32;
                let mut val = rv as u32;
                let mut ci = *cur_band.get_unchecked(a) as usize;
                let mut rem_w = w;
                while rem_w > 0 {
                    if rem == 0 {
                        ci += 1;
                        let b = *bands.get_unchecked(ci);
                        let bstart = bands.get_unchecked(ci - 1).end();
                        rem = b.end() - bstart;
                        val = (b.code() << bits) | b.dst();
                    }
                    let take = rem_w.min(rem);
                    let base = _mm256_set1_epi32(val as i32);
                    _mm256_storeu_si256(
                        edges_ptr.add(j) as *mut __m256i,
                        _mm256_add_epi32(base, ramp0),
                    );
                    if take > 8 {
                        _mm256_storeu_si256(
                            edges_ptr.add(j + 8) as *mut __m256i,
                            _mm256_add_epi32(base, ramp1),
                        );
                    }
                    j += take as usize;
                    val = val.wrapping_add(take);
                    rem -= take;
                    rem_w -= take;
                }
                *cur_band.get_unchecked_mut(a) = ci as u32;
                *cur_rv.get_unchecked_mut(a) = (u64::from(rem) << 32) | u64::from(val);
            } else {
                j = wire_cross_rv(a, w, j, bands, bits, &mut cur_band, &mut cur_rv, edges);
            }
        } else {
            let rec_idx = i;
            let c = rec >> 8;
            i += 1;
            if w == 127 {
                while i < rlen && (*records.get_unchecked(i) >> 8) == c {
                    i += 1;
                }
            }
            if rec_idx == mark_thick_rec {
                j = wire_cross_rv(a, 1, j, bands, bits, &mut cur_band, &mut cur_rv, edges);
            }
        }
    }
    assert_eq!(j, m);
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_records_narrow(
    records: &[u16],
    p: u32,
    limit: u32,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let mut cur_band = [0u32; 256];
    let mut cur_rv = [0u64; 256];
    init_cursors_rv(bands, cursors, thin, bits, &mut cur_band, &mut cur_rv);
    let mut j = 0usize;
    maximal(records, |c, pos, width| {
        split(c, pos, width, p, limit, |c, _, w, keep| {
            if !keep {
                return;
            }
            j = wire_cross_rv(
                usize::from(c),
                w,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges,
            );
        });
    });
    assert_eq!(j, edges.len());
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_records_wide(
    records: &[u16],
    p: u32,
    limit: u32,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut cur_band = [0u32; 256];
    let mut cur_rem = [0u32; 256];
    let mut cur_dst = [0u32; 256];
    let mut cur_code = [0u32; 256];
    for a in 0..256 {
        if thin[a] == 0 {
            continue;
        }
        let ci = cursors[a];
        let b = bands[ci];
        let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
        cur_band[a] = ci as u32;
        cur_rem[a] = b.end() - bstart;
        cur_dst[a] = b.dst();
        cur_code[a] = b.code();
    }
    let mut j = 0usize;
    maximal(records, |c, pos, width| {
        split(c, pos, width, p, limit, |c, _, mut w, keep| {
            if !keep {
                return;
            }
            let a = usize::from(c);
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
                let mut d = cur_dst[a];
                let code = cur_code[a];
                for k in 0..take as usize {
                    edges[j + k] = d;
                    extra[j + k] = code;
                    d = d.wrapping_add(1);
                }
                j += take as usize;
                cur_dst[a] = d;
                cur_rem[a] -= take;
                w -= take;
            }
        });
    });
    assert_eq!(j, edges.len());
}

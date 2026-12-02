#![forbid(unsafe_code)]

//! Matched state-of-the-art Forward `OpenCells` control (`Ctrl_Fwd_Sota`):
//! `Slot4` (`OutQ16` 1008/1024 + `[u32; 256]` direct offset + lazy `thin[a]` + hoisted `NO_MARK`)
//! + zero-heap `OverlaidAos6::<false>` (`0 B` extra endpoint scratch)
//! + `wire_fwd` + `DecoupledFwdWalk` (`K=8, S=32, SLAB=2048, B=128`, `<= 80 KiB` arena).

use crate::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch, INLINE,
};
use crate::lanes_fwd_decoupled::{self, emit_fwd, walk_fwd_decoupled, ArenaFwd};
use crate::lanes_lf_decoupled::WalkTelemetry;
use crate::open_lf::Cap;
use crate::outq_slot4::{self, Heads, QueuesOf, Spill, FOLD_CHUNK, FOLD_STRIDE};

#[derive(Default)]
pub struct OpenFwdSotaKernel {
    pub(crate) spill: Spill,
    pub endpoint: EndpointScratch,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub arena_2k: ArenaFwd<2048>,
    pub telemetry: WalkTelemetry,
}

impl OpenFwdSotaKernel {
    pub fn scratch_bytes(&self) -> usize {
        self.spill.scratch_bytes()
            + self.endpoint.scratch_bytes()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + self.arena_2k.scratch_bytes()
    }

    pub fn arena_bytes(&self) -> usize {
        self.arena_2k.scratch_bytes()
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
    ) -> bool {
        self.try_run_mode::<false>(records, n, p, cap, out)
    }

    pub fn try_run_lit(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> bool {
        self.try_run_mode::<true>(records, n, p, cap, out)
    }

    fn try_run_mode<const LIT_FAST: bool>(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> bool {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        // Forward OutQ16 stores queues inside `out[..n + INLINE]`, so it requires `out` sized first.
        out.resize(n + INLINE, 0);
        let Some((heads, thick_rows, thin, thick, m, mark, ns)) =
            self.pass1_slot4(records, p, cap, out)
        else {
            return false;
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n as u32);
        let first = starts(all);
        let mut write = starts(thick);

        let need = arena_words_aos6(ns, m as usize);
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

        let cursors = induced_aos6_overlay::<false>(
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

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        wire_fwd_edges::<FOLD_CHUNK, FOLD_STRIDE>(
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

        if lanes_fwd_decoupled::fits(wide, self.lens.len(), m, bits, 32) {
            walk_fwd_decoupled::<8, 32, 2048, 128, LIT_FAST>(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.arena_2k,
                out,
                Some(&mut self.telemetry),
            );
        } else {
            self.telemetry.blocks_fallback += 1;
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
        const LIMIT: u32 = 16;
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

        // Check injectivity on the fly; if adjacent equal-byte thin records appear, fall back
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

        // Fast injective scan with two-phase `p`-hoisting and 256-rec `NO_EPOCH` batching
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
        const LIMIT: u32 = 16;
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

/// `mibz2::bwt::InverseBwt` adapter for `OpenFwdSotaKernel` with `Segmented` fallback.
pub struct OpenFwdSotaCells {
    pub kernel: OpenFwdSotaKernel,
    pub fallback: mibz2::bwt::Segmented,
    pub max_rn_pct: usize,
    pub lit_fast: bool,
    pub open_blocks: usize,
    pub fallback_blocks: usize,
}

std::thread_local! {
    static NEXT_FWD_LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Default for OpenFwdSotaCells {
    fn default() -> Self {
        let lit = NEXT_FWD_LIT.with(|c| c.get());
        Self::new(21, lit)
    }
}

impl OpenFwdSotaCells {
    pub fn set_next_default_lit(lit: bool) {
        NEXT_FWD_LIT.with(|c| c.set(lit));
    }

    pub fn new(max_rn_pct: usize, lit_fast: bool) -> Self {
        Self {
            kernel: OpenFwdSotaKernel::default(),
            fallback: mibz2::bwt::Segmented::default(),
            max_rn_pct,
            lit_fast,
            open_blocks: 0,
            fallback_blocks: 0,
        }
    }
}

impl mibz2::bwt::InverseBwt for OpenFwdSotaCells {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.fallback_blocks += 1;
        self.fallback.invert(ll, counts, orig_ptr, out);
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
        self.fallback_blocks += 1;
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
        if let Some(cap) = crate::open_lf::open_cap(recs.len(), n, orig_ptr, 16, self.max_rn_pct) {
            let ok = if self.lit_fast {
                self.kernel.try_run_lit(recs, n, orig_ptr, cap, out)
            } else {
                self.kernel.try_run(recs, n, orig_ptr, cap, out)
            };
            if ok {
                self.open_blocks += 1;
                return true;
            }
        }
        self.fallback_blocks += 1;
        self.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}

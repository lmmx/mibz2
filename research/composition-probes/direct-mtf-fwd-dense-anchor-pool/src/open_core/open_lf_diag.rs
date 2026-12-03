#![forbid(unsafe_code)]
//! Diagnostic repaired Backward `OpenLF` (`D1_lf_repaired`) with `InlLong` spelling in
//! `cycle_tape_lf`, used to isolate the exact causal sources of `#2392`'s physical i9 Wikidata
//! regression against Forward `V1_dmtf_v2_inllong`.

use super::cycle_tape_lf::{walk_cycle_rle_crc_with_tape, CycleArena, CycleSpec};
use super::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch, INLINE,
};
use mibz2::{ErrorKind, Kernels};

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

#[derive(Default)]
pub struct OpenLfDiagKernel {
    pub endpoint: EndpointScratch,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub u16_buf: Vec<u16>,
    pub cycle_arena: CycleArena,
}

impl OpenLfDiagKernel {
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

    #[inline(never)]
    pub fn finish_and_decode(
        &mut self,
        f: &DirectLfPass,
        n: u32,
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
        let first = super::starts(all);
        let mut write = super::starts(thick);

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
        let cursors = induced_aos6_overlay::<false>(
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
        );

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

        walk_cycle_rle_crc_with_tape::<true>(
            CycleSpec::K12_S32_16K,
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
                let ci = cur_band[a] as usize + 1;
                let b = bands[ci];
                let bstart = bands[ci - 1].end();
                cur_band[a] = ci as u32;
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
                d += 1;
            }
            j += take as usize;
            cur_dst[a] = d;
            cur_rem[a] -= take;
            w -= take;
        }
    }
    debug_assert_eq!(j, m);
}

#![forbid(unsafe_code)]
//! Repaired Zero-`OutQ16` Backward `OpenLF` finish+wire+walk engine (`#![forbid(unsafe_code)]`)
//! operating directly on `OpenLfKernel`'s public fields (`u16_buf`, `edges`, `bands`, `spelling`,
//! `inline16`, `lens`, `endpoint`, `extra`).
//!
//! Directly targets both real-Wikidata obstructions uncovered by Stage 1 Callgrind dissection:
//! 1. **Branchless SIMD wiring (`W4Inl`, `W8Inl`, `W16Branchless`)** eliminating `#2392`'s
//!    `wire_tail_5_to_16` variable-length scalar loop (`83,973 Bcm` on 37 Wikidata blocks) and
//!    unpredictable `w > 4` (`7.4%` of thin runs / `35.9%` of `m` rows) branch mispredictions,
//!    plus branchless SIMD stores inside `wire_cross_rv`.
//! 2. **V2 `InlLong` / `Dual2Inl` reverse-tape spelling (`walk_cycle_v2::<true>`)** composing
//!    `#2391`'s deferred `total_bwt` + inlined fast-`LONG` + 2-wide `(l0 | l1) < 32` (`89.1%`
//!    dual-fast hit rate on real Wikidata) directly into zero-`OutQ16` Reverse `OpenLF`.

use direct_mtf_openlf_reverse_simd::open_core::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band,
};
use direct_mtf_openlf_reverse_simd::open_core::{DirectLfPass, OpenLfKernel};
use mibz2::{ErrorKind, Kernels};

use crate::cycle_v2::{walk_cycle_v2, CycleV2Arena, SpellMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireMode {
    /// Original `#2392` `16B` store + `#[cold] wire_tail_5_to_16` scalar loop (ablation control).
    OrigW4Cold,
    /// `16B` unconditional store + inline branchless `16B`/`32B` tail stores (zero scalar loop).
    W4Inl,
    /// `32B` unconditional store (`96.3%` of Wikidata thin runs branchless) + inline `32B` for `w > 8`.
    W8Inl,
    /// `64B` unconditional store (`100%` width-branchless for all `w <= 16`).
    W16Branchless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenLfV2Config {
    pub wire: WireMode,
    pub spell: SpellMode,
    pub anchors: usize,
    pub lanes: usize,
}

impl OpenLfV2Config {
    pub const fn new(wire: WireMode, spell: SpellMode) -> Self {
        Self {
            wire,
            spell,
            anchors: 32,
            lanes: 12,
        }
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

/// Complete Zero-`OutQ16` Reverse `OpenLF` from `DirectLfPass` using repaired wiring and V2 spelling.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn finish_openlf_v2(
    lf: &mut OpenLfKernel,
    cycle_v2: &mut CycleV2Arena,
    f: &DirectLfPass,
    n: u32,
    cfg: OpenLfV2Config,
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

    let need = arena_words_aos6(ns, m as usize + 32);
    if lf.edges.len() < need {
        let add = need - lf.edges.len();
        lf.edges.reserve_exact(add);
        lf.edges.resize(need, 0);
    }

    {
        let (strips_raw, rest_edges) = lf.edges.split_at_mut(3 * ns);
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

    lf.bands.clear();
    lf.spelling.clear();
    if n >= 65_536 && lf.spelling.capacity() < 48 * 1024 {
        lf.spelling
            .reserve_exact(48 * 1024 - lf.spelling.capacity());
    }

    let cursors = induced_aos6_overlay::<false>(
        &mut lf.endpoint,
        &mut lf.edges,
        &mut lf.bands,
        &mut lf.spelling,
        &mut lf.inline16,
        &mut lf.lens,
        ns,
        n,
        m,
        &thin,
    );

    let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
    let wide = lf.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let need_edges = m as usize + 32;
    if lf.edges.len() < need_edges {
        lf.edges.resize(need_edges, 0);
    }
    lf.extra.clear();
    if wide {
        lf.extra.resize(m as usize, 0);
    }

    if !wide {
        let edges_pad = &mut lf.edges[..m as usize + 32];
        match cfg.wire {
            WireMode::OrigW4Cold => wire_lf_orig_w4cold(
                &lf.u16_buf,
                &lf.bands,
                &cursors,
                &thin,
                bits,
                m as usize,
                edges_pad,
            ),
            WireMode::W4Inl => wire_lf_w4_inl(
                &lf.u16_buf,
                &lf.bands,
                &cursors,
                &thin,
                bits,
                m as usize,
                edges_pad,
            ),
            WireMode::W8Inl => wire_lf_w8_inl(
                &lf.u16_buf,
                &lf.bands,
                &cursors,
                &thin,
                bits,
                m as usize,
                edges_pad,
            ),
            WireMode::W16Branchless => wire_lf_w16_branchless(
                &lf.u16_buf,
                &lf.bands,
                &cursors,
                &thin,
                bits,
                m as usize,
                edges_pad,
            ),
        }
    } else {
        wire_lf_thin_wide(
            &lf.u16_buf,
            &lf.bands,
            &cursors,
            &thin,
            m as usize,
            &mut lf.edges[..m as usize],
            &mut lf.extra[..m as usize],
        );
    }

    // Reuse L2-hot `lf.u16_buf` (`thin_runs`) directly as Phase-A's `tape: Vec<u16>`.
    walk_cycle_v2::<true>(
        cfg.anchors,
        cfg.lanes,
        cfg.spell,
        &mut lf.edges[..m as usize],
        &lf.extra,
        &lf.spelling,
        &lf.inline16,
        &lf.lens,
        n as usize,
        mark,
        bits,
        &mut lf.u16_buf,
        cycle_v2,
        out,
        kernels,
    )
}

#[inline(always)]
fn init_cursors(
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
) -> ([u32; 256], [u64; 256]) {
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
    (cur_band, cur_rv)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_cross_rv_scalar(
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

/// Branchless-store band-crossing helper: since `take <= w <= 16` and `edges_padded` has +32 slack,
/// every sub-piece writes with fixed-width 16B/32B stores (zero variable-trip inner scalar loop).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_cross_rv_simd(
    a: usize,
    mut w: u32,
    mut j: usize,
    m: usize,
    bands: &[Band],
    bits: u32,
    cur_band: &mut [u32; 256],
    cur_rv: &mut [u64; 256],
    edges_padded: &mut [u32],
) -> usize {
    let rv = cur_rv[a];
    let mut rem = (rv >> 32) as u32;
    let mut val = rv as u32;
    let mut ci = cur_band[a] as usize;
    while w > 0 && j < m {
        if rem == 0 {
            ci += 1;
            let b = bands[ci];
            let bstart = bands[ci - 1].end();
            rem = b.end() - bstart;
            val = (b.code() << bits) | b.dst();
        }
        let take = w.min(rem);
        let v = val;
        let dst: &mut [u32; 4] = (&mut edges_padded[j..j + 4]).try_into().unwrap();
        *dst = [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)];
        if take > 4 {
            let v4 = v.wrapping_add(4);
            let d2: &mut [u32; 4] = (&mut edges_padded[j + 4..j + 8]).try_into().unwrap();
            *d2 = [
                v4,
                v4.wrapping_add(1),
                v4.wrapping_add(2),
                v4.wrapping_add(3),
            ];
            if take > 8 {
                let v8 = v.wrapping_add(8);
                let d3: &mut [u32; 8] = (&mut edges_padded[j + 8..j + 16]).try_into().unwrap();
                *d3 = [
                    v8,
                    v8.wrapping_add(1),
                    v8.wrapping_add(2),
                    v8.wrapping_add(3),
                    v8.wrapping_add(4),
                    v8.wrapping_add(5),
                    v8.wrapping_add(6),
                    v8.wrapping_add(7),
                ];
            }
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
fn wire_tail_5_to_16_orig(dst: &mut [u32], v4: u32, rem_w: u32) {
    let mut v = v4;
    for e in &mut dst[..rem_w as usize] {
        *e = v;
        v = v.wrapping_add(1);
    }
}

#[inline(never)]
fn wire_lf_orig_w4cold(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 16);
    let (mut cur_band, mut cur_rv) = init_cursors(bands, cursors, thin, bits);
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
                wire_tail_5_to_16_orig(&mut edges_padded[j + 4..j + 16], v.wrapping_add(4), w - 4);
            }
            cur_rv[a] = rv.wrapping_sub(w_hi - w64);
            j += w as usize;
        } else {
            j = wire_cross_rv_scalar(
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

#[inline(never)]
fn wire_lf_w4_inl(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 16);
    let (mut cur_band, mut cur_rv) = init_cursors(bands, cursors, thin, bits);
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
                let v4 = v.wrapping_add(4);
                let d2: &mut [u32; 4] = (&mut edges_padded[j + 4..j + 8]).try_into().unwrap();
                *d2 = [
                    v4,
                    v4.wrapping_add(1),
                    v4.wrapping_add(2),
                    v4.wrapping_add(3),
                ];
                if w > 8 {
                    let v8 = v.wrapping_add(8);
                    let d3: &mut [u32; 8] = (&mut edges_padded[j + 8..j + 16]).try_into().unwrap();
                    *d3 = [
                        v8,
                        v8.wrapping_add(1),
                        v8.wrapping_add(2),
                        v8.wrapping_add(3),
                        v8.wrapping_add(4),
                        v8.wrapping_add(5),
                        v8.wrapping_add(6),
                        v8.wrapping_add(7),
                    ];
                }
            }
            cur_rv[a] = rv.wrapping_sub(w_hi - w64);
            j += w as usize;
        } else {
            j = wire_cross_rv_simd(
                a,
                w,
                j,
                m,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges_padded,
            );
        }
    }
    debug_assert_eq!(j, m);
}

#[inline(never)]
fn wire_lf_w8_inl(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 16);
    let (mut cur_band, mut cur_rv) = init_cursors(bands, cursors, thin, bits);
    let mut j = 0usize;
    for &rec in thin_runs {
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let rv = cur_rv[a];
        let w64 = u64::from(w);
        let w_hi = w64 << 32;
        if rv >= w_hi && j < m {
            let v = rv as u32;
            let dst: &mut [u32; 8] = (&mut edges_padded[j..j + 8]).try_into().unwrap();
            *dst = [
                v,
                v.wrapping_add(1),
                v.wrapping_add(2),
                v.wrapping_add(3),
                v.wrapping_add(4),
                v.wrapping_add(5),
                v.wrapping_add(6),
                v.wrapping_add(7),
            ];
            if w > 8 {
                let v8 = v.wrapping_add(8);
                let d2: &mut [u32; 8] = (&mut edges_padded[j + 8..j + 16]).try_into().unwrap();
                *d2 = [
                    v8,
                    v8.wrapping_add(1),
                    v8.wrapping_add(2),
                    v8.wrapping_add(3),
                    v8.wrapping_add(4),
                    v8.wrapping_add(5),
                    v8.wrapping_add(6),
                    v8.wrapping_add(7),
                ];
            }
            cur_rv[a] = rv.wrapping_sub(w_hi - w64);
            j += w as usize;
        } else {
            j = wire_cross_rv_simd(
                a,
                w,
                j,
                m,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges_padded,
            );
        }
    }
    debug_assert_eq!(j, m);
}

#[inline(never)]
fn wire_lf_w16_branchless(
    thin_runs: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 16);
    let (mut cur_band, mut cur_rv) = init_cursors(bands, cursors, thin, bits);
    let mut j = 0usize;
    for &rec in thin_runs {
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let rv = cur_rv[a];
        let w64 = u64::from(w);
        let w_hi = w64 << 32;
        if rv >= w_hi && j < m {
            let v = rv as u32;
            let dst: &mut [u32; 16] = (&mut edges_padded[j..j + 16]).try_into().unwrap();
            *dst = [
                v,
                v.wrapping_add(1),
                v.wrapping_add(2),
                v.wrapping_add(3),
                v.wrapping_add(4),
                v.wrapping_add(5),
                v.wrapping_add(6),
                v.wrapping_add(7),
                v.wrapping_add(8),
                v.wrapping_add(9),
                v.wrapping_add(10),
                v.wrapping_add(11),
                v.wrapping_add(12),
                v.wrapping_add(13),
                v.wrapping_add(14),
                v.wrapping_add(15),
            ];
            cur_rv[a] = rv.wrapping_sub(w_hi - w64);
            j += w as usize;
        } else {
            j = wire_cross_rv_simd(
                a,
                w,
                j,
                m,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges_padded,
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

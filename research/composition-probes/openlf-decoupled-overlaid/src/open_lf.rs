#![forbid(unsafe_code)]

//! Backward-LF `OpenCells` (`OpenLF`) composed with zero-heap `OverlaidAos6` endpoint
//! induction (`0 B` extra scratch, `LIMIT ∈ {16, 24, 32}`) and decoupled `K`-lane chase-and-spell
//! walks (`BackRa` and `RevFwd_L1Buf`, `<= 80 KiB` bounded arena).

use crate::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch, INLINE,
};
use crate::lanes_lf_decoupled::{
    self, emit_lf, walk_coupled4, walk_decoupled, ArenaLf, WalkTelemetry,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LfWalkKind {
    /// Coupled 4-lane backward baseline (`K=4, S=16, SLAB=4096`; matches `#2360`).
    Coupled4,
    /// Decoupled `BackRa` (`K=4, S=16, SLAB=4096, B=128` = 80 KiB; pure decoupling ablation).
    BackRaK4S16B128,
    /// Decoupled `BackRa` (`K=8, S=16, SLAB=2048, B=128` = 48 KiB; anchor-starvation ablation).
    BackRaK8S16B128,
    /// Decoupled `BackRa` (`K=8, S=32, SLAB=2048, B=64` = 80 KiB).
    BackRaK8S32B64,
    /// Decoupled `BackRa` (`K=8, S=32, SLAB=2048, B=128` = 80 KiB; primary balanced config).
    BackRaK8S32B128,
    /// Decoupled `BackRa` with `LIT_FAST` (`K=8, S=32, SLAB=2048, B=128` = 80 KiB).
    BackRaK8S32B128Lit,
    /// Decoupled `BackRa` (`K=8, S=48, SLAB=1024, B=128` = 56 KiB; high-anchor ablation).
    BackRaK8S48B128,
    /// Decoupled `BackRa` (`K=10, S=32, SLAB=1536, B=128` = 63 KiB).
    BackRaK10S32B128,
    /// Decoupled `BackRa` (`K=12, S=32, SLAB=1536, B=128` = 66 KiB).
    BackRaK12S32B128,
    /// Decoupled `RevFwd_L1Buf` (`K=8, S=32, SLAB=2048, B=128` = 80 KiB; standard left-aligned `inline`).
    RevFwdK8S32B128,
    /// Decoupled `RevFwd_L1Buf` with `LIT_FAST` (`K=8, S=32, SLAB=2048, B=128` = 80 KiB).
    RevFwdK8S32B128Lit,
}

impl LfWalkKind {
    pub const fn right_align(self) -> bool {
        !matches!(
            self,
            LfWalkKind::RevFwdK8S32B128 | LfWalkKind::RevFwdK8S32B128Lit
        )
    }

    pub const fn anchors(self) -> usize {
        match self {
            LfWalkKind::Coupled4 | LfWalkKind::BackRaK4S16B128 | LfWalkKind::BackRaK8S16B128 => 16,
            LfWalkKind::BackRaK8S48B128 => 48,
            _ => 32,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireVariant {
    /// Original `#2360` `A5` wire (`w <= 4` 16B SSE2 fast path).
    Fast4,
    /// Streamlined `V2` wire (`w <= 4` 16B + `w <= 8` 32B SSE2 fast path, zero-branch `p` skip).
    Fast8,
}

#[derive(Clone, Copy, Debug)]
pub struct LfConfig {
    pub limit: u32,
    pub walk: LfWalkKind,
    pub wire: WireVariant,
}

impl LfConfig {
    pub const COUPLED4_L16: Self = Self {
        limit: 16,
        walk: LfWalkKind::Coupled4,
        wire: WireVariant::Fast4,
    };
    pub const BACKRA_K8_S32_B128_L16: Self = Self {
        limit: 16,
        walk: LfWalkKind::BackRaK8S32B128,
        wire: WireVariant::Fast8,
    };
    pub const BACKRA_K8_S32_B128_L24: Self = Self {
        limit: 24,
        walk: LfWalkKind::BackRaK8S32B128,
        wire: WireVariant::Fast8,
    };
    pub const BACKRA_K8_S32_B128_L32: Self = Self {
        limit: 32,
        walk: LfWalkKind::BackRaK8S32B128,
        wire: WireVariant::Fast8,
    };
    pub const REVFWD_K8_S32_B128_L16: Self = Self {
        limit: 16,
        walk: LfWalkKind::RevFwdK8S32B128,
        wire: WireVariant::Fast8,
    };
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

    pub fn dense(n: usize, limit: u32) -> Cap {
        let (max_m, num) = if limit <= 16 {
            (256_000u32, 27u64)
        } else if limit <= 24 {
            (272_000u32, 29u64)
        } else {
            (288_000u32, 31u64)
        };
        Cap {
            m: max_m.min((n as u64 * num / 100) as u32),
            strips: 16_384,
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
    pub endpoint: EndpointScratch,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub arena_4k: ArenaLf<4096>,
    pub arena_2k: ArenaLf<2048>,
    pub arena_1536: ArenaLf<1536>,
    pub arena_1k: ArenaLf<1024>,
    pub telemetry: WalkTelemetry,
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
            + self.arena_4k.scratch_bytes()
            + self.arena_2k.scratch_bytes()
            + self.arena_1536.scratch_bytes()
            + self.arena_1k.scratch_bytes()
    }

    pub fn arena_bytes(&self) -> usize {
        self.arena_4k.scratch_bytes()
            + self.arena_2k.scratch_bytes()
            + self.arena_1536.scratch_bytes()
            + self.arena_1k.scratch_bytes()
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

    #[inline(always)]
    fn push_thick_piece(
        f: &mut FirstPass,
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
    fn pass1_fallback(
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
            if width <= limit {
                let a = usize::from(c);
                if p.wrapping_sub(pos) < width {
                    f.mark = f.m + (p - pos);
                }
                f.thin[a] += width;
                f.m += width;
            } else if p.wrapping_sub(pos) >= width {
                Self::push_thick_piece(&mut f, edges, cap_strips, c, pos, width);
            } else {
                split(c, pos, width, p, limit, |c, x, w, keep| {
                    if keep {
                        let a = usize::from(c);
                        if p.wrapping_sub(x) < w {
                            f.mark = f.m + (p - x);
                        }
                        f.thin[a] += w;
                        f.m += w;
                    } else {
                        Self::push_thick_piece(&mut f, edges, cap_strips, c, x, w);
                    }
                });
            }
        });
        if f.m > cap.m || f.ns > cap.strips {
            return None;
        }
        Some(f)
    }

    /// Pass 1 over `records`: zero `OutQ16`, zero `out` writes, two-phase `p`-hoisted loop
    /// (once `pos > p`, the inner loop never checks `p` again).
    #[inline(never)]
    fn pass1_fast(&mut self, records: &[u16], p: u32, limit: u32, cap: Cap) -> Option<FirstPass> {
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

        // Phase A: until we pass `p`
        while i < rlen && pos <= p {
            let rec = records[i];
            let c = rec >> 8;
            let w = u32::from(rec & 0xFF);
            if c == prev_c {
                return self.pass1_fallback(records, p, limit, cap);
            }
            if w <= limit {
                if p - pos < w {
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
                while i < rlen && (records[i] >> 8) == c {
                    width += u32::from(records[i] & 0xFF);
                    i += 1;
                }
                let byte = c as u8;
                let a = usize::from(byte);
                f.thin[a] = thin[a];
                if p - pos >= width {
                    Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, width);
                } else {
                    let end = pos + width;
                    if pos < p {
                        Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, p - pos);
                    }
                    mark = m;
                    f.mark_thick_rec = rec_idx;
                    thin[a] += 1;
                    f.thin[a] = thin[a];
                    m += 1;
                    if p + 1 < end {
                        Self::push_thick_piece(&mut f, edges, cap_strips, byte, p + 1, end - p - 1);
                    }
                }
                pos += width;
                prev_c = c;
            }
        }

        // Phase B: `pos > p` — zero mark checks in hot thin loop!
        while i < rlen {
            let rec = records[i];
            let c = rec >> 8;
            let w = u32::from(rec & 0xFF);
            if c == prev_c {
                return self.pass1_fallback(records, p, limit, cap);
            }
            if w <= limit {
                thin[usize::from(c as u8)] += w;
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
                f.thin[a] = thin[a];
                Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, width);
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

    pub fn try_run(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cfg: LfConfig,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<FirstPass> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let f = self.pass1_fast(records, p, cfg.limit, cap)?;
        self.finish_and_walk(&f, records, n as u32, p, cfg, out);
        Some(f)
    }

    #[inline(never)]
    fn finish_and_walk(
        &mut self,
        f: &FirstPass,
        records: &[u16],
        n: u32,
        p: u32,
        cfg: LfConfig,
        out: &mut Vec<u8>,
    ) {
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

        let need = arena_words_aos6(ns, m as usize + 8);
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

        let right_align = cfg.walk.right_align();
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
        let need_edges = m as usize + 8;
        if self.edges.len() < need_edges {
            self.edges.resize(need_edges, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        // Sequential L-order wiring of `edges_lf[0..m]`
        if !wide && fast_records {
            match cfg.wire {
                WireVariant::Fast4 => wire_lf_fast4_narrow(
                    records,
                    cfg.limit,
                    mark_thick_rec,
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    m as usize,
                    &mut self.edges[..m as usize + 8],
                ),
                WireVariant::Fast8 => wire_lf_fast8_narrow(
                    records,
                    cfg.limit,
                    mark_thick_rec,
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    m as usize,
                    &mut self.edges[..m as usize + 8],
                ),
            }
        } else if !wide {
            wire_lf_records_narrow(
                records,
                p,
                cfg.limit,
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
                cfg.limit,
                &self.bands,
                &cursors,
                &thin,
                &mut self.edges[..m as usize],
                &mut self.extra[..m as usize],
            );
        }

        let anchors = cfg.walk.anchors();
        if lanes_lf_decoupled::fits(wide, self.lens.len(), m, bits, anchors) {
            let e = &mut self.edges[..m as usize];
            let sp = &self.spelling;
            let inl = &self.inline16;
            let lns = &self.lens;
            let tel = Some(&mut self.telemetry);
            match cfg.walk {
                LfWalkKind::Coupled4 => {
                    walk_coupled4(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_4k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK4S16B128 => {
                    walk_decoupled::<4, 16, 4096, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_4k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK8S16B128 => {
                    walk_decoupled::<8, 16, 2048, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK8S32B64 => {
                    walk_decoupled::<8, 32, 2048, 64, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK8S32B128 => {
                    walk_decoupled::<8, 32, 2048, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK8S32B128Lit => {
                    walk_decoupled::<8, 32, 2048, 128, true, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK8S48B128 => {
                    walk_decoupled::<8, 48, 1024, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_1k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK10S32B128 => {
                    walk_decoupled::<10, 32, 1536, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_1536,
                        out,
                        tel,
                    );
                }
                LfWalkKind::BackRaK12S32B128 => {
                    walk_decoupled::<12, 32, 1536, 128, false, false, true>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_1536,
                        out,
                        tel,
                    );
                }
                LfWalkKind::RevFwdK8S32B128 => {
                    walk_decoupled::<8, 32, 2048, 128, false, true, false>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
                LfWalkKind::RevFwdK8S32B128Lit => {
                    walk_decoupled::<8, 32, 2048, 128, true, true, false>(
                        e,
                        sp,
                        inl,
                        lns,
                        n as usize,
                        mark,
                        bits,
                        &mut self.arena_2k,
                        out,
                        tel,
                    );
                }
            }
        } else {
            self.telemetry.blocks_fallback += 1;
            if right_align {
                emit_lf::<true>(
                    &self.edges[..m as usize],
                    &self.extra,
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n as usize,
                    mark,
                    bits,
                    out,
                );
            } else {
                emit_lf::<false>(
                    &self.edges[..m as usize],
                    &self.extra,
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n as usize,
                    mark,
                    bits,
                    out,
                );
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

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_fast4_narrow(
    records: &[u16],
    limit: u32,
    mark_thick_rec: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 4);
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
    let fast_w = limit.min(4);
    let mut j = 0usize;
    let mut i = 0usize;
    let rlen = records.len();
    while i < rlen {
        let rec = records[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if w <= fast_w {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j < m {
                let v = rv as u32;
                let dst: &mut [u32; 4] = (&mut edges_padded[j..j + 4]).try_into().unwrap();
                *dst = [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)];
                cur_rv[a] = rv.wrapping_sub(w_hi - w64);
                j += w as usize;
                i += 1;
                continue;
            }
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
            i += 1;
        } else if w <= limit {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j + (w as usize) <= m {
                let mut val = rv as u32;
                for e in &mut edges_padded[j..j + w as usize] {
                    *e = val;
                    val = val.wrapping_add(1);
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
            i += 1;
        } else {
            if i == mark_thick_rec {
                j = wire_cross_rv(
                    a,
                    1,
                    j,
                    bands,
                    bits,
                    &mut cur_band,
                    &mut cur_rv,
                    &mut edges_padded[..m],
                );
            }
            let c = rec >> 8;
            i += 1;
            while i < rlen && (records[i] >> 8) == c {
                i += 1;
            }
        }
    }
    debug_assert_eq!(j, m);
}

/// `WireW1`: dedicated 4-byte non-overlapping store for `w == 1` (eliminating 16B overlapping
/// store-forwarding stalls and `[v,v+1,v+2,v+3]` vector build on 60-75% of thin runs) + 16B
/// SSE2 store for `2 <= w <= 4`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_fast8_narrow(
    records: &[u16],
    limit: u32,
    mark_thick_rec: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 4);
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
    const ONE_HI: u64 = 1u64 << 32;
    const ONE_STEP: u64 = ONE_HI - 1;
    let fast4 = limit.min(4);
    let mut j = 0usize;
    let mut i = 0usize;
    let rlen = records.len();
    while i < rlen {
        let rec = records[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if w == 1 {
            let rv = cur_rv[a];
            if rv >= ONE_HI && j < m {
                edges_padded[j] = rv as u32;
                cur_rv[a] = rv.wrapping_sub(ONE_STEP);
                j += 1;
                i += 1;
                continue;
            }
            j = wire_cross_rv(
                a,
                1,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                &mut edges_padded[..m],
            );
            i += 1;
        } else if w <= fast4 {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j < m {
                let v = rv as u32;
                let dst: &mut [u32; 4] = (&mut edges_padded[j..j + 4]).try_into().unwrap();
                *dst = [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)];
                cur_rv[a] = rv.wrapping_sub(w_hi - w64);
                j += w as usize;
                i += 1;
                continue;
            }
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
            i += 1;
        } else if w <= limit {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j + (w as usize) <= m {
                let mut val = rv as u32;
                for e in &mut edges_padded[j..j + w as usize] {
                    *e = val;
                    val = val.wrapping_add(1);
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
            i += 1;
        } else {
            if i == mark_thick_rec {
                j = wire_cross_rv(
                    a,
                    1,
                    j,
                    bands,
                    bits,
                    &mut cur_band,
                    &mut cur_rv,
                    &mut edges_padded[..m],
                );
            }
            let c = rec >> 8;
            i += 1;
            while i < rlen && (records[i] >> 8) == c {
                i += 1;
            }
        }
    }
    debug_assert_eq!(j, m);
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
    maximal(records, |c, pos, width| {
        if width <= limit {
            j = wire_cross_rv(
                usize::from(c),
                width,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges,
            );
        } else if (pos..pos + width).contains(&p) {
            j = wire_cross_rv(
                usize::from(c),
                1,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                edges,
            );
        }
    });
    debug_assert_eq!(j, edges.len());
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
    maximal(records, |c, pos, width| {
        let emit_w = if width <= limit {
            width
        } else if (pos..pos + width).contains(&p) {
            1
        } else {
            0
        };
        if emit_w == 0 {
            return;
        }
        let a = usize::from(c);
        let mut w = emit_w;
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
            for idx in j..j + take as usize {
                edges[idx] = d;
                extra[idx] = code;
                d += 1;
            }
            j += take as usize;
            cur_dst[a] = d;
            cur_rem[a] -= take;
            w -= take;
        }
    });
    debug_assert_eq!(j, edges.len());
}

/// Admission gate matching shipped `src/open.rs` (`r/n < 0.10` outright, `0.10..max_rn_pct/100`
/// dense cap, else `None` -> `Segmented`).
#[inline]
pub fn open_cap(recs: usize, n: usize, p: u32, limit: u32, max_rn_pct: usize) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        return None;
    }
    if recs * 10 < n {
        Some(Cap::NONE)
    } else if recs * 100 < n * max_rn_pct {
        Some(Cap::dense(n, limit))
    } else {
        None
    }
}

/// `mibz2::bwt::InverseBwt` adapter for `OpenLfKernel` with `Segmented` fallback.
pub struct OpenLfCells {
    pub kernel: OpenLfKernel,
    pub fallback: mibz2::bwt::Segmented,
    pub cfg: LfConfig,
    pub max_rn_pct: usize,
    pub open_blocks: usize,
    pub fallback_blocks: usize,
}

std::thread_local! {
    static NEXT_LF_CFG: std::cell::Cell<LfConfig> = const { std::cell::Cell::new(LfConfig::BACKRA_K8_S32_B128_L16) };
}

impl OpenLfCells {
    pub fn set_next_default_cfg(cfg: LfConfig) {
        NEXT_LF_CFG.with(|c| c.set(cfg));
    }

    pub fn new(cfg: LfConfig, max_rn_pct: usize) -> Self {
        Self {
            kernel: OpenLfKernel::default(),
            fallback: mibz2::bwt::Segmented::default(),
            cfg,
            max_rn_pct,
            open_blocks: 0,
            fallback_blocks: 0,
        }
    }
}

impl Default for OpenLfCells {
    fn default() -> Self {
        let cfg = NEXT_LF_CFG.with(|c| c.get());
        Self::new(cfg, 21)
    }
}

impl mibz2::bwt::InverseBwt for OpenLfCells {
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
        if let Some(cap) = open_cap(recs.len(), n, orig_ptr, self.cfg.limit, self.max_rn_pct) {
            if self
                .kernel
                .try_run(recs, n, orig_ptr, self.cfg, cap, out)
                .is_some()
            {
                self.open_blocks += 1;
                return true;
            }
        }
        self.fallback_blocks += 1;
        self.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}
